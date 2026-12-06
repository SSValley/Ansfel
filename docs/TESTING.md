# Testing

## Automated checks

Run formatting, tests, Clippy, and build commands from CONTRIBUTING.md. CI also
checks the macOS dependency graph and cross-checks both Apple architectures.
Native calls cannot be fully validated by a Linux logic test or a cross-compile.

## Manual macOS checks

Use dedicated clients and obtain permission before actions that disconnect a
character or modify system settings. Record the commit and macOS version, but
do not publish real character names, private paths, or unrelated window titles.

| Scenario | Expected result |
| --- | --- |
| No clients running | Clear empty state; game-only close is disabled |
| Multiple clients | One main window per process; no Unity helper strips |
| No Screen Recording grant | Process labels remain usable; explanatory message |
| Authorized current app | Character/class names appear where titles are available |
| Click each client | Correct process becomes active; feedback matches reality |
| Backtick and previous/next | One step per press, wraparound; no held-key repeat |
| Numbered slots | Match displayed order; missing slots do not activate another app |
| Shortcut conflict | Registration failure is visible; mouse switching still works |
| Disable shortcuts / quit Ansfel | Registered keys are released |
| Close dialog Cancel / Escape | No quit requests or Dock changes |
| Confirm game close | Only confirmed clients get normal quit requests |
| New client after confirmation | New client is not closed; launcher step is blocked |
| Refused or delayed quit | Accurate status after timeout; no force kill |
| Combined close | Games exit before launcher quit is requested |
| Launcher only | Combined action can quit it without a game client |
| Dock cleanup | Only recognized game/launcher entries removed; other entries/order preserved |
| No matching Dock entries | No Dock restart |
| Already closed apps | Combined action can clear leftover icons |
| Minimized / hidden / other Space | Document actual behavior; do not assume success from request acceptance |

Dock tests should compare the before/after pinned and recent arrays and the
`show-recents` setting. Keep snapshots local. Avoid using screenshots with
personal information in pull requests.

## Distribution checks, deferred

Apple silicon/Intel runtime coverage, signed update permission retention,
notarization, installers, and App Store sandbox behavior belong to the separate
signing/packaging milestone.
