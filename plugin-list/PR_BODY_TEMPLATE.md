# Java Executor — Notepad++ Plugin List submission

Add Java Executor to the architecture-specific Notepad++ Plugin List.

- Plugin: Java Executor
- Author: its-xths
- Source: https://github.com/its-xths/java-executor
- Architecture: [x64 / x86 / ARM64]
- Plugin List file: [src/pl.x64.json / src/pl.x86.json / src/pl.arm64.json]
- Version: [release version]
- Notepad++ compatibility: 8.4.3 and newer

The entry was generated from the matching release package by `scripts/package.ps1`. ARM64 was built by the native `windows-11-arm` GitHub Actions runner; x64/x86 were built by the Windows x64 runner. Its `id` is the SHA-256 fingerprint of the exact downloadable ZIP, and the release ZIP contains `JavaExecutor.dll` at its root.

Validation performed before submission:

- [ ] GitHub Release asset downloads successfully.
- [ ] ZIP contains `JavaExecutor.dll` at its root.
- [ ] DLL file version matches the Plugin List version.
- [ ] Plugin List `id` matches the SHA-256 of the release ZIP.
- [ ] `folder-name` and DLL basename both equal `JavaExecutor`.
- [ ] Plugin loads in the matching architecture of Notepad++.
- [ ] Plugin Admin listing, install, remove, and update are tested using the debug procedure in the Notepad++ manual.

Only modify the architecture list(s) for binaries that have passed these checks.
