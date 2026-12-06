# Architecture

## Modules

| Module | Responsibility |
| --- | --- |
| `src/lib.rs` | Window model, client selection, shortcut targeting, quit-plan validation |
| `src/macos.rs` | Quartz metadata, AppKit activation, client/launcher quit requests |
| `src/desktop.rs` | egui interface, confirmation dialogs, close sequencing and status |
| `src/shortcuts.rs` | Registered global shortcuts, conflict reporting, repeat filtering |
| `src/dock.rs` | Exact-ID filtering of pinned/recent Dock entries |
| `src/main.rs` | Desktop entry point and read-only CLI modes |

## Window selection and switching

Normal windows from recognized Dofus owners are filtered to remove small Unity
helper surfaces. The largest eligible window per process is selected; visibility,
title availability, and window ID break ties. Selection is heuristic. Process and
window IDs are session-specific and are revalidated before actions.

Switching targets a process through AppKit. A deprecated public Process Manager
fallback handles background user-initiated activation when AppKit declines it.
The UI checks which process actually becomes active before reporting success.
This does not raise an arbitrary secondary window by its Quartz window ID.

## Close sequencing

Confirmation captures a snapshot. Only matching confirmed PID/window pairs can
receive a game quit request. New clients are excluded. The combined action waits
for requested clients to exit, checks for other Dofus clients, then quits only
confirmed launchers with recognized bundle IDs. Timeouts and refusals are shown
instead of escalating to a force kill.

Dock cleanup runs only after successful combined closure and a further check
that games/launchers are no longer running. It edits only matching application
IDs in pinned/recent arrays. Unrelated entries and settings are preserved. The
Dock is restarted with SIGTERM to reload changed lists; this differs from the
normal quit requests sent to games and launchers.

## Native boundary

Core Foundation values borrowed from window arrays remain within the owner's
lifetime. Type checks precede string, number, dictionary, and array operations.
Owned Create/Copy values are released through RAII wrappers. AppKit UI actions
require the main thread. Unsafe operations and their safety assumptions must
remain documented and reviewable.

## Known limitations

- macOS-only native integration; no Windows or Linux GUI.
- Minimized-window restoration and full-screen/Space transitions are not guaranteed.
- Character titles depend on game formats and macOS privacy authorization.
- Numbered slots shift with displayed process order when clients close.
- Bare backtick is global until shortcuts are disabled or the app quits.
- Preferences, custom bindings, and character identities are not persisted.
- Development ad-hoc signing can invalidate existing privacy approval.
- Dock internals and deprecated activation APIs need future compatibility work.
- No sandbox/App Store compatibility claim; Dock editing is a particular concern.
- Unit tests cover logic; OS actions still require live integration testing.
