# Java Executor architecture

Java Executor is a native Windows Notepad++ plugin. The source is built separately for x64, x86, and ARM64; each binary must match the architecture of the Notepad++ process loading it. The plugin is written in Rust and exposes the Notepad++ plugin entry points from a Windows DLL. It uses Win32 controls for the dockable console and starts the JDK tools as child processes.

## Main components

### Notepad++ integration

`src/lib.rs` implements the plugin entry points, registers the plugin commands, creates the dockable console, handles Notepad++ notifications, and applies the console theme. The dock panel uses Notepad++'s docking API and can follow the host light/dark appearance or use a manual theme override.

### Console interface

The console is a native dockable panel. Its toolbar provides Compile, Compile && Run, Run, Insert Template, Clear, Stop, and Source. The output uses a Rich Edit control so compiler diagnostics and program output can have separate colors. The standard-input composer is a larger multiline edit control with a drawn placeholder, automatic focus while Java stdin is available, Enter-to-send behavior, and Shift+Enter for a line break.

Ctrl+mouse wheel over the output or input area scales the console fonts and the input composer height together. Input and Send are disabled when there is no Java runtime process accepting stdin. The Enter key is consumed by the input control subclass so it does not trigger the Windows default-button alert sound.

### Settings

Settings are stored in `%APPDATA%\\JavaExecutor\\settings.ini`. The settings loader supports JDK location, extra classpath, `javac` arguments, JVM arguments, program arguments, Java release, working directory, environment variables, template style, console theme, and automatic clearing of previous output.

### Build and execution

The plugin resolves `java.exe` and `javac.exe` from the configured JDK, `JAVA_HOME`, or `PATH`. It snapshots the current editor buffer, writes the source to a per-file cache, and launches the Java tools directly with `std::process::Command`. It does not invoke `cmd.exe` or PowerShell to execute Java.

A worker thread performs compilation and process management so the Notepad++ UI thread remains available. Standard output and standard error are read independently and posted back to the console. Runtime stdin is kept in a shared writer while the Java process is alive. Stop requests terminate the active child process.

## Architecture targets

| Notepad++ architecture | Rust target | Plugin List file |
| --- | --- | --- |
| x64 | `x86_64-pc-windows-msvc` | `src/pl.x64.json` |
| x86 (32-bit) | `i686-pc-windows-msvc` | `src/pl.x86.json` |
| ARM64 | `aarch64-pc-windows-msvc` | `src/pl.arm64.json` |

The build and packaging scripts keep each architecture in a separate output directory and generate a ZIP, SHA-256 checksum, and Plugin List JSON entry. Local development uses `-Architecture local` for x64 and x86. ARM64 is built by GitHub Actions on a native `windows-11-arm` runner, so a developer PC does not need the ARM64 MSVC toolchain. The Windows CI workflow builds all three targets for pushes, pull requests, and manual runs. The release workflow builds and packages all three targets when a `v*` tag is pushed. ARM64 packages are kept as validation artifacts by default; the public release includes one only when the repository variable `ARM64_RUNTIME_VALIDATED` is set to `true` after a matching Notepad++ runtime test. A successful build is not a substitute for testing in the matching Notepad++ build.

## Source layout

| Path | Purpose |
| --- | --- |
| `src/lib.rs` | Plugin entry points, native controls, process execution, settings, and tests |
| `build.rs` | Windows DLL version and product metadata |
| `scripts/build.ps1` | Rust test and release build |
| `scripts/install.ps1` | Local Notepad++ plugin installation |
| `scripts/package.ps1` | Release ZIP, SHA-256, and Plugin List metadata generation |
| `.github/workflows/windows.yml` | x64, x86, and native ARM64 CI builds |
| `.github/workflows/release.yml` | Tagged multi-architecture build and gated release workflow |
| `plugin-list/` | Notepad++ Plugin List submission notes and PR template |
| `examples/` | Java smoke-test source |

## Plugin commands and shortcuts

The registered Plugin Commands are Compile, Compile && Run, Run, Open Java Console, Open Settings, Theme, and Clear Console. Clear Console is a separate Plugins-menu command so Notepad++ can expose its shortcut through Shortcut Mapper. The console toolbar also has a Clear button.

| Command | Default shortcut |
| --- | --- |
| Compile | Shift+F8 |
| Run | Shift+F10 |
| Compile && Run | Ctrl+Shift+E |
| Open Java Console | Shift+F12 |
| Clear Console | Ctrl+Shift+X |

Users can remap plugin commands under Settings → Shortcut Mapper → Plugin Commands.

## Current scope

Each release package targets one Windows/Notepad++ architecture (x64, x86, or ARM64). It runs individual Java source files and supports manually configured dependencies through the extra classpath setting. Automatic Maven and Gradle project model discovery is outside the current scope.
