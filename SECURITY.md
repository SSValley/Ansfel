# Security

## Supported versions

Ansfel is pre-release. Security fixes are maintained on the default branch;
there are no supported stable release branches yet.

## Reporting a vulnerability

Do not post credentials, exploit details involving other users, or private logs
in a public issue. If the repository's Security tab offers private vulnerability
reporting, use that channel. If it is not enabled, open a minimal issue asking a
maintainer to establish a private reporting channel, without including exploit
details or sensitive data. Maintainers should enable GitHub private vulnerability
reporting before public launch.

A useful private report includes the affected commit/version, macOS version,
reproduction steps, impact, and any proposed fix. Remove account data and
unrelated application-window titles from evidence.

## Areas requiring care

- Native FFI memory ownership and thread boundaries.
- Global shortcuts and focus changes between applications.
- Exact process/window targeting for quit requests.
- Targeted Dock changes and preservation of unrelated settings.
- Code signing and macOS privacy authorization after an update.

Never work around a permission issue by changing the macOS privacy database,
weakening signature requirements, or granting broad access silently.
