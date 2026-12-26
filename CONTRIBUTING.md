# Contributing

Thanks for helping improve Java Executor.

## Requirements

- Windows and Git
- Rust stable via [rustup](https://rustup.rs/)
- Visual Studio C++ Build Tools and Windows SDK components for the target architecture
- A JDK with `java` and `javac` for end-to-end plugin testing

## Build and test

```powershell
.\scriptsuild.ps1 -Architecture x64
.\scriptsuild.ps1 -Architecture x86
.\scriptsuild.ps1 -Architecture arm64
```

Use `-Architecture all` to build all targets. The script runs the Rust test suite on x64. Test each generated DLL in a matching Notepad++ architecture before claiming support.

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

Before opening a pull request, run the build and tests, test the affected feature in Notepad++, update relevant documentation, and include screenshots for UI changes. Explain what changed and how you tested it.
