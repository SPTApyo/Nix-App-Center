# User guide

How to use Nix App Center. Short on purpose.

## The idea

1. Try: the app starts without being installed. Close it and nothing
   changed.
2. Add to Configuration: the app is written into your configuration.
   Nothing is installed yet.
3. Apply: your system is rebuilt and the app is installed. A card at the
   bottom of the sidebar says what waits to be applied. Once built, Nix App
   Center lists what changes (updated, added, removed apps) and switches only
   when you confirm.

The first time you add an app, Nix App Center asks to add one import line to
your configuration. It shows the change before writing anything.

The pages are in the sidebar on the left, with search at its top on every
page: results show in Explore as you type, and Ctrl+F jumps to the field. At
the bottom are Settings and this machine, which opens History.

An app's page lists its recent versions and says whether each one is ready to
download: Use holds the app there. Below, What Nix App Center Writes shows the
exact Nix line keeping the app adds.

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

## Extensions

VS Code, GIMP, OBS Studio, Inkscape, Kodi, mpv, RetroArch and a few others
take extensions. Open the app, then Choose… in its Extensions section: search,
tick the ones you want, Save, and Apply. They come with the app on every
computer using your configuration. The trash button removes one.

VS Code then only has the extensions chosen there: the ones you added from
inside it stop showing. Remove them all to go back.

## Proprietary and insecure apps

Nix installs a proprietary app, such as Steam or Discord, only with your
permission. When you add one, Nix App Center asks: allow this app, or allow
every proprietary app you add from now on (Settings can change that
later). Only the apps you add are allowed, nothing else on your system.
If your configuration already allows the app, nothing is asked.

An app nixpkgs marks insecure asks every time, with its known
vulnerabilities.

## Updates

The Updates page shows what can be updated. Update refreshes your
configuration's nixpkgs, then applies.

To stay on a version, open the app, then Use one under Versions, or Choose a
Version… for older ones. Release it from the same place or from Updates.

An app from another flake may have no ready build. If its flake has its own
binary cache, Nix App Center offers it when you add the flake in
Settings, and from the Download Size tile of the app's page. Use it only
for a flake you trust: its server signs what you install. Settings lists
the caches in use and removes them.

## Going back

Something broke after an apply? Undo is right in the apply dialog. Later,
the History page shows every earlier version as a tree, with the apps each
one added, removed or updated, even when another tool made it. Pick one to see what switching to it changes, then
Switch: the apps you added with Nix App Center go back too, and nothing is
deleted, so you can come back the same way.

## Settings

Settings holds everything there is to set. The first group is about Nix App
Center: where your configuration is, search, updates, clean-ups. The second,
This Computer, lists the options your own NixOS configuration declares: change
them there, then Apply and Rebuild.

## Storage

The Storage page shows what fills the Nix store. Free Up Space removes what
nothing uses anymore. Why Is It Here?, in an app's menu in the Installed page,
says what keeps it in the store: old generations, the running system or a
running program. The generations themselves are listed in the History page. Clean Up Automatically,
in Settings, deletes unused paths and generations older than 30 days every
week.

## Keyboard

Ctrl+1 to Ctrl+5 open Explore, Installed, Updates, History and Storage, Ctrl+F
searches, Ctrl+comma opens Settings and Alt+Left goes back. Hold Alt to see the underlined letter of
each button: Alt and that letter press it. Ctrl+? lists every shortcut.

## When it goes wrong

- Apps go to the wrong place: open Settings and look at Detected. Leave
  the fields empty to let Nix App Center find your configuration.
- Apply fails: open Show Details in the progress window. The last error
  line is usually the one that matters, and it is often in your own
  configuration, not in the app you added.
- A task takes too long: Stop in its progress window works like Ctrl+C.
  Activating a new system is never cut short, it ends first. The logs of
  the last tasks are behind Logs, in the History page.
- A release upgrade fails: the progress window lists the NixOS checks your
  configuration did not pass. Fix them, then try again.
- A package needs a file you download yourself (requireFile, often for a
  license or a login): download it, then choose it in the progress window.
  The next apply goes on with it.
- Unusual setup: Settings, Advanced, Apply command. Put the command you
  run by hand. Start it with sudo if it needs root.
