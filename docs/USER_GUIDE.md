# Devices · Rust beta 1

## First launch

Keep the portable folder separate from your installed copy. Quit older copies of Devices and close any other software that controls these peripherals. Open Devices.exe. A supported device appears in the sidebar when Windows exposes its matching USB interface. Detection runs about every three seconds. Add Device (Scanner) requests another scan. The demo uses sample values and both devices even if neither is connected.

## Mouse

Use the original 8K receiver or a USB cable. USB takes priority. If multiple matching devices are present on the same preferred connection, disconnect the extra unit. A receiver can remain visible while the mouse sleeps. Wake the mouse and use Refresh or F5.

- Click a colored stage square to select it. Drag its slider four logical pixels per 50 DPI. Type a number and press Enter, or use Up and Down. Values snap to 50–26000 DPI in 50-DPI steps. The three-dot menu also adjusts or selects a stage.
- Enabled stages sets the count from one through six. Lowering the count can change the active stage.
- Polling offers 125, 250, 500, 1000, 2000, 4000 or 8000 Hz. Changing the rate can briefly disconnect the pointer. Readback confirms the setting only. Actual USB packet frequency has not been measured here.
- Sensor controls LP, HP and Corded modes, lift-off distance, ripple control, angle snapping and Motion Sync. Timing accepts 1–30 ms debounce and 15–1800 seconds dormancy. Use Apply or Enter.
- Wait for verification before another change. If verification fails, refresh to check what the device actually accepted. A failed readback does not undo a setting.

Battery reports are passive. The estimate can remain high for a few minutes after charging. The app does not infer charging state. **Show in system tray** offers separate icons, a combined widget or the number alone.

**Combined widget** keeps the mouse and charge together. It stacks them in one visible slot and expands automatically when two slots are side by side. To restore the wide layout, drag the double-arrow icon next to the battery in the taskbar. If both icons are in overflow, drag the battery out first. A dash readout means the app is waiting for a fresh reading. The widget keeps its slots for up to ten seconds during a disconnect.

## Keyboard

Onboard restores the saved hardware profile. Static, Breathe, Wave and Twinkle use the chosen color. Rainbow, Soft Rainbow and Spectrum generate colors. Off blacks out the lighting. Use the color dialog, presets, brightness and animation speed. Selecting a preset from Onboard or Off activates Static.

Software effects continue while the window is hidden. Quit from the tray to request restoration of the onboard profile. Your software choice remains saved for the next launch. Competing lighting utilities can override the effect.

## Window and preferences

Drag the title bar, double-click to maximize or restore, use the pin to stay on top, and drag the lower-right corner to resize. The wheel scrolls the details panel. Tab moves through visible controls. Escape cancels numeric editing or closes a menu.

The first normal launch imports compatible settings from HKCU\Software\Devices\Device Control when no Rust preferences exist. Subsequent changes are saved to HKCU\Software\PeriHub\Rust. The startup menu uses the current user's Run value named Devices. Disable startup in this copy before moving or deleting its executable.

Command-line arguments include --demo, --tray for a hidden launch and --quit to ask the running Rust instance to exit. Only one Rust window runs per Windows session. Close the demo from the tray before trying live mode.
