# Contributing

Thanks for helping improve Java Executor.

## Requirements

- Windows and Git
- Rust stable via [rustup](https://rustup.rs/)
- MSVC C++ tools and a Windows SDK for the architecture you build locally
- A JDK with `java` and `javac` for end-to-end plugin testing

## Build and test locally

Build x64 and x86 with the local toolchain:

```powershell
.\scripts\build.ps1 -Architecture local
```

You can build one target with `-Architecture x64` or `-Architecture x86`. The local script runs Rust tests on x64. ARM64 is built in GitHub Actions on a native `windows-11-arm` runner; no local ARM64 Visual Studio workload is required. The `windows.yml` workflow builds all three targets for pushes to `main` and feature branches, pull requests, and manual runs.

Test each available DLL in a matching Notepad++ architecture before claiming runtime support. A successful cross-build alone does not prove that the plugin loads or behaves correctly.

## Changes

Create a focused branch, for example `feature/console-history`, `fix/stdin-focus`, or `docs/update-readme`. Keep commits small and use messages such as:

```text
feat: add console input history
fix: correct stdin focus
docs: update architecture guide
refactor: simplify build scripts
```

## Issues and pull requests

For bugs, include reproduction steps, expected and actual results, Windows and Notepad++ versions, architecture, and relevant logs or screenshots. For security issues, do not open a public issue; use GitHub's private vulnerability reporting.

Before opening a pull request, run the local build and tests, test the affected feature in Notepad++, update relevant documentation, and include screenshots for UI changes. Explain what changed and how you tested it. The CI workflow must pass for x64, x86, and ARM64. Runtime support must also be checked in the matching Notepad++ architecture before a binary is published.
