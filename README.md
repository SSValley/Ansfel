# Ansfel

A macOS desktop companion for managing multiple Dofus clients, written in Rust.
Switch characters with a click or a keyboard shortcut, and close clients together
when you finish playing.

**Status: early development.** Ansfel is currently a source-built desktop app,
not a notarized download or a Mac App Store release. Compatibility across all
Dofus versions, keyboard layouts, and macOS window modes is not guaranteed.

## Features

- Detect Dofus clients and show character/class names when macOS permits it.
- Click a character to bring its client forward.
- Use global shortcuts to select a character or cycle through the team.
- Keep the switcher above normal game windows.
- Close confirmed Dofus clients with normal quit requests.
- Close Dofus first, then Ankama Launcher, with targeted Dock cleanup.

Ansfel is an independent project. It is not affiliated with or endorsed by
Ankama. Dofus and Ankama names and trademarks belong to their respective owners.
No game assets are bundled.

## Requirements

- macOS 14 or newer for the desktop app.
- Rust stable with Cargo, rustfmt, and Clippy.
- Xcode Command Line Tools (`xcode-select --install` if needed).
- A running Dofus client for window detection and switching.

The native GUI and integration require macOS. Pure selection logic can also be
tested on other platforms. Apple silicon and Intel targets are checked in CI;
this is not a substitute for testing both on real Macs.

## Run from source

Clone this repository, open a terminal in its root directory, then run:

```sh
cargo run --locked
```

A local development app bundle can be built with:

```sh
sh scripts/build-macos-app.sh
```

Open `target/Ansfel.app` in Finder. Signing for distribution, notarization,
installers, automatic updates, and App Store packaging are future work.
See [Permissions](docs/PERMISSIONS.md) before granting access to a local build.

### Terminal tools

```sh
cargo run --locked -- --list   # Detected Dofus clients
cargo run --locked -- --watch  # Print changes; Ctrl-C stops
cargo run --locked -- --all    # Application-window diagnostics
```

These modes only read metadata. `--all` can reveal titles belonging to other apps;
review diagnostic output before posting it publicly.

## Shortcuts

| Shortcut | Action |
| --- | --- |
| Backtick (\`) | Next character; wrap to the first |
| Control–Option–1 through 9 | Select that character in the displayed order |
| Control–Option–Right Arrow | Next character |
| Control–Option–Left Arrow | Previous character |

Each press advances once; holding a key does not repeat switching. Slots follow
the displayed process order and shift when clients close. With no active Dofus
client, next chooses the first and previous chooses the last.

**Backtick is captured globally while shortcuts are enabled**, including when
other apps are in front. Turn off **Enable global shortcuts** to type it normally.
The binding uses the physical backquote key; the printed symbol can differ by
keyboard layout. Conflicting bindings are reported in the window. Preferences
and custom bindings are not saved yet. Closing Ansfel quits it and releases its
shortcuts.

## Closing clients and cleaning the Dock

**Close all Dofus…** asks for confirmation, then requests a normal quit for the
listed clients. It does not force-kill games or change the Dock.

**Close Dofus + Launcher…** waits for Dofus to exit, then requests a normal quit of
the confirmed Ankama Launcher apps. If a client refuses or remains open, the
launcher stays running. New clients opened after confirmation are not closed.
Quit prompts and timeouts are reported in Ansfel.

After the combined close succeeds, Ansfel removes only Dofus and Ankama Launcher
entries from pinned/recent Dock apps. Other entries and the global recent-apps
setting are preserved. The Dock briefly restarts if entries changed. The same
button can clear leftover icons when both apps are already closed. The
confirmation explains this system-preference change.

## Privacy and permissions

Screen Recording permission is needed to read character names on macOS versions
that restrict window titles. Without it, Ansfel uses process labels. Global
shortcuts do not require Input Monitoring or Accessibility permission.

The current app does not capture screenshots, record audio, collect arbitrary
keystrokes, inject into games, or send network requests. Build and development
tools do access package registries and advisory sources.

Read the [privacy statement](PRIVACY.md), [permission troubleshooting guide](docs/PERMISSIONS.md),
and [known limitations](docs/ARCHITECTURE.md#known-limitations).

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
```

GitHub Actions runs macOS checks and dependency-policy checks. See
[CONTRIBUTING.md](CONTRIBUTING.md) for dependency audits, the test matrix, and
contribution guidance. Signing and packaging are intentionally outside this
publication-cleanup milestone.

## Roadmap

- Reliable distribution signing and permission onboarding.
- Configurable shortcuts and saved preferences.
- Window previews and capture feasibility checks.
- Broader testing across Macs, keyboard layouts, Spaces, and full-screen modes.
- A sandbox feasibility study before any Mac App Store submission.

## License

Ansfel source is licensed under the [MIT license](LICENSE). Dependencies retain
their own licenses; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
