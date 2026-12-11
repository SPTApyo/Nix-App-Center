# User guide

How to use Nix App Center. Short on purpose.

## The idea

1. **Try**: the app starts without being installed. Close it and nothing
   changed.
2. **Add to Configuration**: the app is written into your configuration.
   Nothing is installed yet.
3. **Apply**: your system is rebuilt and the app is installed. The Apply
   Changes button shows at the bottom of the sidebar whenever something
   changed. Once
   built, Nix App Center lists what changes (updated, added, removed apps)
   and switches only when you confirm.

The first time you add an app, Nix App Center asks to add one import line to
your configuration. It shows the change before writing anything.

The pages are in the sidebar on the left, with search at its top on every
page: results show in Explore as you type, and Ctrl+F jumps to the field. Beside
Explore, Your Configuration
shows this machine, what waits to be applied with the Apply button, and the
last generations; on a narrow window, the button at the top right opens it.
An app's page shows the recent versions nixpkgs shipped on a line, filled
when one is ready to download: pick one to hold the app there. Below, What Nix App
Center Writes shows the exact Nix line keeping the app adds.

## What is installed

Installed apps show a pill: a green check, then where the app is (house:
your home, screen: the system, layers: Flatpak, box with an arrow: AppImage).
Its tooltip says how: as a package or through a module. The Installed page
leaves out the check.

If your own configuration installs an app, its page shows the file and
line, and Take Over moves it to Nix App Center.

To install an app you added another way, open it, then Installation Options…
in its menu. The trash button next to the main button removes the app, whatever
installed it.

The Installed page lists every app in one list, tagged with where it comes
from (Nix App Center, System, User), with a filter field. Tools holds the
command-line packages you kept, Tried the apps you ran with Try.

## Proprietary and insecure apps

Nix installs a proprietary app, such as Steam or Discord, only with your
permission. When you add one, Nix App Center asks: allow this app, or allow
every proprietary app you add from now on (Preferences can change that
later). Only the apps you add are allowed, nothing else on your system.
If your configuration already allows the app, nothing is asked.

An app nixpkgs marks insecure asks every time, with its known
vulnerabilities.

## Updates

The Updates page shows what can be updated. Update refreshes your
configuration's nixpkgs, then applies.

To stay on a version, open the app, then pick one on its Recent Versions
line, or Choose a Version… for older ones. Release it from the same place or from Updates.

An app from another flake may have no ready build. If its flake has its own
binary cache, Nix App Center offers it when you add the flake in
Preferences, and from the Download Size tile of the app's page. Use it only
for a flake you trust: its server signs what you install. Preferences lists
the caches in use and removes them.

## Going back

Something broke after an apply? Undo is right in the apply dialog. Later,
the History page shows every earlier version as a tree, with the apps each
one added, removed or updated, even when another tool made it. Pick one to see what switching to it changes, then
Switch: the apps you added with Nix App Center go back too, and nothing is
deleted, so you can come back the same way.

## Storage

The Storage page shows what fills the Nix store. Free Up Space removes what
nothing uses anymore. Why Is It Here?, in an app's menu in the Installed page,
says what keeps it in the store: old generations, the running system or a
running program. The generations themselves are listed in the History page. Clean Up Automatically,
in Preferences, deletes unused paths and generations older than 30 days every
week.

## Keyboard

Ctrl+1 to Ctrl+5 open Explore, Installed, Updates, History and Storage, Ctrl+F
searches and Alt+Left goes back. Hold Alt to see the underlined letter of
each button: Alt and that letter press it. Ctrl+? lists every shortcut.

## When it goes wrong

- **Apps go to the wrong place**: open Preferences and look at Detected. Leave
  the fields empty to let Nix App Center find your configuration.
- **Apply fails**: open Show Details in the progress window. The last error
  line is usually the one that matters, and it is often in your own
  configuration, not in the app you added.
- **Unusual setup**: Preferences, Advanced, Apply command. Put the command you
  run by hand. Start it with sudo if it needs root.
