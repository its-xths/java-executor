# Notepad++ Plugin List submission

Java Executor is built as separate Windows binaries for x64, x86 (32-bit), and ARM64. The package script generates one Plugin List entry per architecture:

- `dist/nppPluginList-entry-x64.json`
- `dist/nppPluginList-entry-x86.json`
- `dist/nppPluginList-entry-arm64.json`

Add each generated object only to its matching architecture list in a fork of [notepad-plus-plus/nppPluginList](https://github.com/notepad-plus-plus/nppPluginList):

| Build | Plugin List file |
| --- | --- |
| x64 | `src/pl.x64.json` |
| x86 | `src/pl.x86.json` |
| ARM64 | `src/pl.arm64.json` |

Do not put an x64 entry in `pl.x86.json`. The generated `id` is the SHA-256 fingerprint of the exact downloadable ZIP. Each ZIP must contain `JavaExecutor.dll` at its root. The installed plugin folder and DLL name must both be `JavaExecutor`.

Submit only architectures whose packages have been built, tested in the matching Notepad++ build, published, and verified with Plugin Admin.
