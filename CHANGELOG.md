# Changelog

## Unreleased

- Set the default Run shortcut to Shift+F10 and Compile && Run to Ctrl+Shift+E.
- Add a local build option for x64 and x86; build ARM64 on a native GitHub-hosted Windows ARM64 runner.
- Update build, release, contribution, architecture, and website instructions to match the multi-architecture workflow.


## 1.0.2

- Corrected the multiline input placeholder rendering.
- Draw the placeholder using the input control's selected font.
- Use the theme's muted text color for the placeholder.
- Simplified the placeholder copy and strengthened empty-input detection.

## 1.0.1

- Added a larger multiline standard-input composer with an inline hint.
- Enter sends input; Shift+Enter inserts a line break.
- Automatically focuses standard input when a Java process starts accepting input.
- Disables standard input when no Java runtime process is accepting input.
- Prevents the Enter key from triggering the Windows default-button alert sound.
- Resizes the input composer with console text zoom using Ctrl+mouse wheel.
- Added a Source button linking to the author's GitHub profile.
- Added Clear Console with Ctrl+Shift+X.
- Fixed the newline-normalization replacement expression in the console output path.

## 1.0.0

- Initial Java Executor release for Notepad++ x64.
- Native dockable Java Console with automatic Notepad++ light/dark following and manual theme overrides.
- Colored compiler diagnostics and program output.
- Compile, Run, and Compile && Run workflows.
- Interactive program input and process cancellation.
- Java boilerplate insertion with compact and traditional templates.
- Configurable JDK, classpath, compiler arguments, JVM arguments, program arguments, release target, working directory, environment variables, and console behavior.
