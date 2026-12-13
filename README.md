<div align="center">

# PeriHub

A compact Windows tray app for peripheral settings, battery monitoring and keyboard lighting.

![Windows](https://img.shields.io/badge/Windows-10%20%2F%2011-4caceb?style=flat-square)
![Stable version](https://img.shields.io/badge/stable-0.6.6-55d076?style=flat-square)

[![Download PeriHub for Windows](images/download-windows.svg)](https://github.com/Saad176/perihub/releases/download/v0.6.6/Devices-0.6.6-Setup.exe)
[![Download Rust beta for Windows x64](images/download-rust.svg)](https://github.com/Saad176/perihub/releases/download/v0.7.0-beta.1/PeriHub-Rust-0.7.0-beta.1-Windows-x64.zip)

**[Stable v0.6.6 · Installer](https://github.com/Saad176/perihub/releases/download/v0.6.6/Devices-0.6.6-Setup.exe)** · **[Rust v0.7.0-beta.1 · Portable ZIP](https://github.com/Saad176/perihub/releases/download/v0.7.0-beta.1/PeriHub-Rust-0.7.0-beta.1-Windows-x64.zip)**

[Stable release notes](https://github.com/Saad176/perihub/releases/tag/v0.6.6) · [Rust beta notes](https://github.com/Saad176/perihub/releases/tag/v0.7.0-beta.1) · [Rust source](https://github.com/Saad176/perihub/tree/v0.7.0-beta.1)

</div>

---

## Get the app

### Stable Windows installer

[Download the installer](https://github.com/Saad176/perihub/releases/download/v0.6.6/Devices-0.6.6-Setup.exe), run **Devices-0.6.6-Setup.exe**, then open **Devices** from the Start menu. The installer includes everything you need. Desktop shortcuts and startup are optional. The [v0.6.6 source and build instructions](https://github.com/Saad176/perihub/tree/v0.6.6) are available separately.

### Rust beta for Windows x64

[Download the portable ZIP](https://github.com/Saad176/perihub/releases/download/v0.7.0-beta.1/PeriHub-Rust-0.7.0-beta.1-Windows-x64.zip) and extract it to a separate folder. This native Rust port of Devices 0.6.16 includes the device images and runs without Python or Qt.

**The beta is unsigned.** It passed 35 offline tests. Windows runtime and physical hardware testing are still pending. Keep your stable installation while trying the beta.

Quit any running copy of Devices from its tray menu. Open **Devices.exe** for connected hardware. The app can resume saved keyboard lighting on launch. To explore the interface with simulated devices, open **Preview.cmd** or run this command in PowerShell from the extracted folder.

```powershell
.\Devices.exe --demo
```

A blue **DEMO** label indicates simulated readings. Demo mode leaves your hardware and saved settings alone. Choose **Quit** in the tray menu before switching to live mode.

### Tray controls

Closing the window keeps Devices running in the tray. Right-click the tray icon to reopen the app, choose **Start with Windows**, or **Quit**. If another installation already starts with Windows, disable startup in that copy before enabling it in the Rust beta.

## Interface preview

<table>
<tr>
<td width="50%" align="center"><b>Mouse</b></td>
<td width="50%" align="center"><b>Keyboard</b></td>
</tr>
<tr>
<td><img src="docs/images/mouse.png" alt="Devices mouse settings with six compact DPI stages" width="420"></td>
<td><img src="docs/images/keyboard.png" alt="Devices keyboard lighting controls and effect selection" width="420"></td>
</tr>
</table>

*These previews show the original Windows interface with sample data. The Rust beta uses the same layout.*

## Currently supported devices

Both builds target these two devices. Hardware testing for the Rust beta is still pending.

| Device | Connection | Available controls |
| :--- | :--- | :--- |
| **AULA SC900 Pro** | Original 8K receiver or USB wired | 1–6 DPI stages, 50-DPI increments, active stage, polling, sensor mode, LOD, Motion Sync, Ripple Control, Angle Snapping, debounce and dormancy |
| **Corsair K95 RGB Platinum** | USB | Onboard restore, Static, Breathe, Rainbow, Soft Rainbow, Wave, Spectrum, Twinkle and Off with brightness, speed and color where applicable |

Have a different device? [Request support](https://github.com/Saad176/perihub/issues/new) with its exact model and connection type. Devices outside this list are not supported yet.

### Mouse details

- Polling rates include **125 / 250 / 500 / 1000 / 2000 / 4000 / 8000 Hz**.
- Type a DPI value, use arrow keys or drag in fine **50-DPI steps**.
- Set the stage count and use the mouse's physical DPI button to cycle stages.
- Battery percentage appears in the app and in the concise tray hover text.
- Wired USB takes priority when both the cable and receiver are present.
- Writes run off the UI thread, with relevant readback checks before success is shown.

### Tray and lighting

- Transparent white outline tray icon.
- One running instance per Windows user.
- Optional **Start with Windows** launches Devices in the tray at sign-in.
- Keyboard software animations continue while the window is hidden.
- Keyboard effect, color, brightness and speed are remembered and reapplied after startup.
- Normal Quit restores the keyboard's saved onboard lighting and keeps the software preference for the next launch.
- Device and mouse-tab selections are remembered.
- Device cards and settings appear only when supported hardware is detected. When no supported devices are present, the app shows an empty state. Plugging or unplugging devices updates the list automatically.

## Things to know

Battery reports can take a few seconds to arrive. Stale readings become unavailable. Polling changes can briefly interrupt the mouse while its transport reconnects. Keyboard software effects require the app to remain running, and other lighting software can override them.

Compatibility and available controls depend on the device and release. Mouse button remapping, macros, LED modes, profile editing, Bluetooth and firmware flashing are not verified or implemented in this release. See the [Rust beta verification checklist](RELEASE_STATUS.md) for the checks completed so far.

## Build the Rust app from source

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

The [legacy directory](legacy/) contains the previous Python implementation for reference. Cargo builds the app from Rust sources.

## Documentation

- [Rust user guide](docs/USER_GUIDE.md)
- [Rust beta release notes](docs/releases/v0.7.0-beta.1.md)
- [Stable release notes](docs/releases/v0.6.6.md)
- [Protocol notes](PROTOCOL_NOTES.md)
- [Verification checklist](RELEASE_STATUS.md)
- [Third-party notices](THIRD_PARTY_NOTICES.md)

PeriHub is an independent project with no affiliation to the device manufacturers. The source is available for inspection. No open-source license has been granted. OEM artwork and dependencies retain their respective rights.
