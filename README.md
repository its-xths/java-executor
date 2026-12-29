# Java Executor for Notepad++

> A lightweight native Notepad++ plugin for compiling and running Java files without leaving the editor.

<img width="1907" height="1068" alt="image" src="https://github.com/user-attachments/assets/4d034023-6f87-471a-888e-241ded73ec16" />

## Features

- Compile the active Java document with `javac`.
- Run the most recently compiled class for the active document.
- Compile and run in one action.
- A dockable console that opens at the bottom by default.
- Automatic light and dark appearance matching Notepad++.
- Red compiler errors, amber warnings, and green successful-build and program output.
- Interactive standard input for programs that read from `System.in`.
- Stop a running Java process.
- Insert a Java starter template at the editor caret.
- Use unsaved editor-buffer content when compiling.
- Configure the JDK, classpath, compiler and JVM options, program arguments, Java release, working directory, and environment variables.
- Launches `java.exe` and `javac.exe` directly without an intermediate command shell.

## Plugins menu

| Command | Shortcut |
| --- | --- |
| Compile | `Shift + F8` |
| Run | `Shift + F10` |
| Compile && Run | `Ctrl + Shift + E` |
| Open Java Console | `Shift + F12` |
| Open Settings | — |
| Theme | — |
| Clear Console | `Ctrl + Shift + X` |

The Theme command cycles through **Follow Notepad++**, **Light**, and **Dark**. Follow Notepad++ is the default.

The console toolbar contains Compile, Compile && Run, Run, Insert Template, Clear, Stop, and Source. The multiline input composer opens at a larger height, automatically receives focus when a Java process starts, and shows a hint explaining how to use stdin. Press Enter to send standard input or Shift+Enter to add a line break. The composer is disabled when no Java process is accepting input. Use Ctrl+mouse wheel over the console or input area to scale the text and composer together. Clear Console is also available with Ctrl+Shift+X. All plugin command shortcuts can be changed under Settings → Shortcut Mapper → Plugin Commands.

## Java templates

Insert Template adds code at the current editor caret.

The default compact template is intended for JDK 25 or newer:

```java
import java.util.*;
import java.io.*;

void main() {
    Solution solution = new Solution();
    solution.sol();
}

class Solution {
    public void sol() {
    }
}
```

For older JDKs, change `template_style` to `traditional` in the settings file. The traditional template uses a regular `public static void main(String[] args)` entry point.

## Requirements

- Windows x64, x86 (32-bit), or ARM64.
- Notepad++ 8.4.3 or newer, matching the architecture of the downloaded plugin.
- A JDK installation containing both `java.exe` and `javac.exe`.
- For local x64/x86 builds: Rust stable, the matching MSVC C++ tools, and a Windows SDK. ARM64 is built by the project GitHub Actions workflow on a native Windows ARM64 runner.

Each release package is architecture-specific. Download only a package that is actually listed on the [Releases page](https://github.com/its-xths/java-executor/releases) and matches your Notepad++ installation. Never install a DLL built for a different architecture. ARM64 is built in CI, but its release package and Plugin List entry are published only after the matching Notepad++ runtime test has passed.

## Install a release

1. Open the [Releases](https://github.com/its-xths/java-executor/releases) page and download the ZIP for your Notepad++ architecture. Only use an architecture package that is listed there.
2. Close Notepad++.
3. Extract `JavaExecutor.dll` into `<Notepad++ directory>\plugins\JavaExecutor\`.
4. Start Notepad++ and open **Plugins → Java Executor → Open Java Console**.

The release ZIP contains `JavaExecutor.dll` at its root because this is the package layout required by Notepad++ Plugin Admin. The Clear Console command is listed separately in the Plugins menu so Notepad++ can expose its Ctrl+Shift+X default in Shortcut Mapper.

## Build from source

Install Rust with [rustup](https://rustup.rs/). For local x64/x86 builds, install the corresponding MSVC C++ tools and a Windows SDK. You do not need to install the ARM64 toolchain locally: GitHub Actions builds that target on a native Windows ARM64 runner. Open PowerShell in the repository directory and run:

```powershell
Set-ExecutionPolicy -Scope Process Bypass -Force
.\scripts\build.ps1 -Architecture local
```

Build both architectures supported by your local toolchain with `-Architecture local`, or build one target with `-Architecture x64` or `-Architecture x86`.

The local DLLs are staged in `dist\x64` and `dist\x86`. The `local` option builds both targets and runs the Rust tests on x64. ARM64 is built separately by `.github/workflows/windows.yml` and `.github/workflows/release.yml` on GitHub-hosted `windows-11-arm` runners. Its CI artifact still needs to be tested in ARM64 Notepad++ before it is published as a release asset. Use `-Architecture all` only on a machine with all three MSVC target toolchains installed.

To install it into a standard Notepad++ installation, close Notepad++ and run:

```powershell
.\scripts\install.ps1 -NotepadPlusPlusPath "C:\Program Files\Notepad++"
```

## Settings

Use **Plugins → Java Executor → Open Settings** to open the configuration file in the current Notepad++ instance. The plugin creates the file at:

```text
%APPDATA%\JavaExecutor\settings.ini
```

Settings are plain text and can be edited with Notepad++ or another text editor. Changes are read when the next Compile, Run, or Compile && Run action starts.

| Setting | Purpose |
| --- | --- |
| `console_theme` | `follow`, `light`, or `dark` |
| `jdk_home` | Optional JDK root directory; leave blank to use `JAVA_HOME` or `PATH` |
| `extra_classpath` | Additional JARs or class directories, separated by semicolons |
| `javac_args` | Extra compiler arguments |
| `java_args` | JVM arguments, such as heap size or assertions |
| `program_args` | Arguments passed to the Java program |
| `release` | Optional `javac --release` value |
| `working_directory` | Working directory; a relative path is resolved from the source file directory |
| `environment` | Extra environment variables in `KEY=VALUE;KEY2=VALUE2` form |
| `template_style` | `compact` or `traditional` |
| `clear_console` | Clear previous output when a new action starts: `true` or `false` |

The default `jdk_home` is blank. Set it to the JDK root, not its `bin` directory.

## Execution details and current limits

- The active document must be saved as a `.java` file and use UTF-8 encoding.
- Compile uses the current editor-buffer snapshot, so unsaved edits are included.
- Run executes the last successful build for the active file. Use Compile && Run to run the current contents.
- The main class is inferred from the Java filename and an optional package declaration.
- Each source file uses a separate cache under `%LOCALAPPDATA%\JavaExecutor\cache`.
- Maven and Gradle project model discovery is not included in v1. Add required dependencies through `extra_classpath`.
- Java compilation and execution are performed by the configured JDK. Rust is used for the native Notepad++ integration and process management.

# Contributing to Java Executor

Thanks for your interest in contributing to Java Executor! Whether it's a bug fix, a new feature, or an improvement to the documentation, all contributions are welcome.

## Getting started

You'll need:

- Windows x64
- [Rust](https://rustup.rs/)
- Git
- JDK (with `java` and `javac`)

Clone the repository:

```powershell
git clone https://github.com/its-xths/java-executor.git
cd java-executor
```

Build and test:

```powershell
.\scripts\build.ps1
```

You can also run tests separately:

```powershell
cargo test --locked
```

## Making changes

Create a separate branch for your work instead of committing directly to `main`.

Suggested naming:

- `feature/console-history`
- `fix/stdin-focus`
- `docs/update-readme`
- `refactor/console`

Keep changes focused and avoid unnecessary dependencies.

## Reporting bugs

Open an issue on [GitHub Issues](https://github.com/its-xths/java-executor/issues) and include:

- What went wrong and how to reproduce it.
- What you expected to happen.
- Your Notepad++ and Windows versions.
- Relevant error messages or screenshots.

For a security issue, avoid posting exploit details in a public issue. Contact the maintainer privately through the repository if private vulnerability reporting is unavailable.

## Commit messages

Use short, descriptive commit messages:

```text
feat: add console input history
fix: resolve stdin focus issue
docs: update installation guide
refactor: simplify theme handling
```

## Pull requests

Before submitting a PR:

1. Make sure the project builds and tests pass.
2. Test your changes in Notepad++ where applicable.
3. Push your branch to GitHub.
4. Open a pull request against `main`.
5. Explain what changed and how you tested it.

Include screenshots for UI changes when useful.

Thanks for helping make Java Executor better!
---

Maintained by [its-xths](https://github.com/its-xths) · [Repository](https://github.com/its-xths/java-executor) · [thexths@gmail.com](mailto:thexths@gmail.com)

## License
MIT. See [LICENSE](LICENSE).
