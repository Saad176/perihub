# PeriHub 0.7.0-beta.1 verification

The starting point was 6e0596f on main. The Rust application targets Windows 10/11 x64 with per-monitor DPI awareness. This is an optional prerelease. The existing stable installer remains available.

## Checks performed off Windows

- Compiled a release Windows GUI executable with Rust 1.90 and MinGW-w64. Checked its PE architecture, resource table and DLL imports.
- Ran 35 Rust tests on Linux. The protocol fixtures exercise all 3,120 stage and DPI pairs, polling codes, timing bounds, stage preservation, sensor verification, retry limits, rejected replies, changed connections and battery decoding.
- Compared 391 complete 65-byte K95 setup and frame packets to output from the original 0.6.16 Python code with a recording stub. The fixture in tests/data/k95.bin contains seven setup packets followed by 32 frames of 12 packets each. For each mode in MODES after Onboard, times are 0, 0.125, 1.5 and 8.25 seconds at RGB 76/172/235, brightness 80%, speed 50%. This is a software comparison.
- Checked simulated UI actions, preferences, stale events, tray geometry, numeric edits, DPI drag and scroll bounds at four scales. Compared the optimized animated preview to a full redraw. Rendered previews use sample values and the Linux fallback font.
- Ran Clippy on the Windows target with warnings denied.

## Remaining Windows checks

The executable has not been run on Windows. No mouse or keyboard was connected during development. The optional installer has not been compiled or tested. There are no measured Windows startup, memory, CPU or latency results. The renderer uses system fonts and custom controls. Text rasterization, native menus, the color picker, accessibility and keyboard navigation can differ from Qt.

1. Quit earlier copies. Start Preview.cmd, confirm a DEMO label, switch devices and tabs, change DPI, brightness, speed and presets. Try 100%, 125%, 150% and 200% scaling, resize, and move across monitors. Test close, tray reopen and Quit. A basic Windows-only launch test is included as tests/smoke-windows.ps1 in the source package.
2. Open the normal app with no peripherals. Check the empty state, then connect each supported device alone and together. Confirm the reported original settings before editing. Capture initial values so you can restore them.
3. On the SC900 Pro, verify a reversible 50-DPI change and restore it. Check stage selection, count, polling, sensor and timing individually. Restore initial settings after each check. Test wired, receiver, sleep, unplug, reconnect and USB priority.
4. Confirm battery clearing, all tray modes, overflow fallback, auto-hide and Explorer restart. Compare readings before and after USB charging.
5. Test all nine keyboard choices. Check brightness, speed, remembered settings after restart and reconnect, and onboard restoration on Quit. Try simultaneous mouse changes.
6. Check start hidden, a second launch, and --quit. Only opt into startup if desired. Turn it off before removing the portable executable.

Before public distribution review the original device artwork rights, protocol attribution, dependency notices and signing. The current scope excludes Bluetooth, macros, button remapping, firmware updates and unrelated peripherals.
