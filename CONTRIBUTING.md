# Contributing to Ansfel

Ansfel is an early-development macOS desktop app. Small, focused changes with
clear reproduction steps and validation are easiest to review.

## Local setup

Install Rust stable and Xcode Command Line Tools on macOS 14 or newer. From the
repository root:

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
```

Keep `Cargo.lock` committed. Do not commit `target/`, app bundles, signing keys,
local preferences, or diagnostic output containing personal data.

## Dependency policy

Install the audit tool from crates.io and run the checks used by CI:

```sh
cargo install cargo-deny --locked
cargo deny --locked check advisories licenses sources
```

The policy in `deny.toml` scopes checks to the two macOS architectures and does
not allow unreviewed Git dependencies. Review advisories before changing a
version or adding an exception. Any advisory exception needs an ID, a concrete
reason, and a review plan. Do not silently disable the audit to make CI pass.

Refresh the dependency license inventory after changing dependencies:

```sh
python3 scripts/generate-third-party-notices.py
```

The inventory reports package metadata; it is not a replacement for including
required license texts when shipping binaries. Read the notices file before
preparing a release.

## Pull requests

Explain the user-visible change, why it is needed, and what was tested. Add tests
for changed selection/targeting rules. Validate native interactions manually on
macOS when they change; unit tests do not prove OS permission behavior.

See [docs/TESTING.md](docs/TESTING.md) for manual scenarios. Never close another
person's active game clients or alter their Dock merely to gather test results
without their permission. Mock or use dedicated test clients when possible.

Use public macOS APIs. Keep unsafe FFI contained and document pointer ownership,
lifetimes, type checks, and thread requirements. Avoid broad process-name
matching for actions that quit applications or change system preferences.

## Project scope

Distribution signing, notarization, installers, automatic updates, and a Mac App
Store edition require a separate release plan. Do not weaken signature checks or
privacy controls to work around development-build permission problems.

Ansfel is independent of Ankama. Do not add game assets, copied upstream code, or
third-party branding without reviewing permission and license requirements.
