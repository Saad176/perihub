# PeriHub Rust beta dependency and artwork notes

This is an independent, personal test build. OEM artwork in the supplied project is embedded in the executable. Obtain the necessary rights before public redistribution. The upstream project has no explicit open-source license.

The Windows application uses Rust, tiny-skia, ab_glyph, hidapi with its Windows native backend, windows-sys and winreg. Cargo.lock records exact versions and transitive dependencies. The portable archive includes dependency license texts in Cargo-licenses.txt. System fonts are loaded from the user's Windows installation.

Mouse packets follow the original project's SC900 Pro implementation and PROTOCOL_NOTES.md. K95 lighting follows the original keyboard_direct.py implementation, which credits the OpenRGB Corsair peripheral controller. Review protocol provenance before public distribution.

## Historical Python inventory

These are the original project's notes. The Python components below are absent from the Rust executable.

| Item | Source / licensing notes |
| :--- | :--- |
| PySide6 / Qt | https://doc.qt.io/qtforpython-6/licenses.html — applicable LGPL/GPL/commercial terms and bundled component licenses must be followed when distributing binaries. |
| hidapi Python package | https://github.com/trezor/cython-hidapi — review its license and the underlying HIDAPI license. |
| Python | https://docs.python.org/3/license.html — PSF and included third-party notices apply to packaged runtime distributions. |
| PyInstaller | https://pyinstaller.org/en/stable/license.html — packaging tool licensing includes an exception for bundled applications. |
| SC900 Pro image | Extracted from the user's supplied AULA software. OEM artwork; redistribution permission has not been established. |
| K95 Platinum image | OEM device artwork retained from the existing project. Original redistribution permission/provenance has not been established. |
| Protocol references | PROTOCOL_NOTES.md and keyboard_direct.py record the vendor captures and published controller references used during development. |

The application's lack of an open-source license does not override third-party licenses. RELEASE_STATUS.md tracks unresolved public-distribution requirements. This file is an inventory, not a complete binary license bundle.
