# macOS permissions

## Character names

Ansfel reads window titles to derive character and class names. macOS may hide
those titles until Screen Recording access is granted. Detection and switching
can still use process labels without access.

For a local app bundle:

1. Open System Settings → Privacy & Security → Screen & System Audio Recording
   (called Screen Recording on some versions).
2. Add the current `target/Ansfel.app` and enable it.
3. Authenticate directly in macOS if requested.
4. Quit and reopen Ansfel.

The current app reads metadata only; it does not record screenshots or audio.
The macOS permission itself allows broader access. Grant it only to a build you
trust. Never share a Mac password in an issue or chat.

When running through `cargo run`, macOS may attribute authorization to the
terminal or application launching the executable. That does not prove that a
separately launched app bundle has the same permission.

## Switch enabled, but names are still missing

The development build script uses ad-hoc signing unless a signing identity is
supplied. An ad-hoc signature's designated requirement is tied to the executable
hash. After a rebuild, an old authorization can remain visible as enabled while
no longer matching the current executable. Toggling off/on does not always
replace the stored signature requirement.

If this happens, remove **only Ansfel's stale entry** from the Screen Recording
list, add the current app again, enable it, then quit and reopen Ansfel. Obtain
the user's approval before changing their permissions. Do not reset unrelated
apps, edit the privacy database, or weaken code-signing requirements.

Stable certificate-based signing is the planned distribution solution. This
repository's local build script can accept an existing identity through
`ANSFEL_SIGNING_IDENTITY`; it does not create certificates or change Keychain
trust. Signing and packaging will be handled in a later milestone.

## Other permissions

The current registered digit, arrow, and backquote shortcuts do not require
Input Monitoring or Accessibility access. Ansfel does not monitor arbitrary
keystrokes. New features requiring different access must explain that access
and receive explicit approval before it is granted.
