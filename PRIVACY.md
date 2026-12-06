# Privacy

This statement describes the current source version of Ansfel, not future
features or third-party game clients.

## Data used locally

Ansfel reads macOS window metadata: application names, process IDs, window IDs,
window titles, bounds, and visibility. Dofus titles are used to display character
and class names. This data is held in memory and refreshed while Ansfel runs.
Ansfel does not intentionally save a history of character activity.

Global keyboard shortcuts are registered with macOS. Ansfel receives events for
those registered combinations; it does not monitor arbitrary typing. Backtick
is a global binding until shortcuts are disabled or Ansfel quits.

## Permissions and system changes

macOS may require Screen Recording permission before returning other apps'
window titles. That permission is broader than Ansfel's present use: the app
does not currently capture pixels or audio. A user can revoke permission in
System Settings at any time; character names may then be unavailable.

Switching activates the selected client. Close actions send normal quit
requests only after confirmation. The combined Dofus/Launcher close also removes
matching pinned/recent Dock entries and refreshes the Dock if needed. Other Dock
items and the global recent-apps setting are preserved.

## Network, sharing, and diagnostics

The current app has no analytics, accounts, advertising, telemetry, or network
requests. Development tools download dependencies and advisory data separately.
No data is sent to project maintainers automatically.

CLI diagnostics print window information to the terminal. The `--all` option can
include other applications' titles. Reports, terminal histories, and screenshots
that users choose to share may therefore contain private information. Redact
unrelated windows, account details, paths, and character names before posting.

Ansfel does not bundle, read, or request Dofus account passwords. Permissions and
data practices of Dofus, Ankama Launcher, and macOS are outside this statement.

Future capture, storage, network, or telemetry features must update this
statement and their permission flow before release.
