# Design

Why Nix App Center works the way it does. The code says what it does; these
notes keep the reasons.

## Principles

- **Try first.** Running a package with nix run is the primary action. Keeping
  it is a deliberate second step.
- **Nix App Center never overwrites anything.** It owns its generated files
  (home, system, and the system settings). Its only change to a file the user
  wrote is one import line per file, added once, after
  showing the exact diff, with explicit consent, and removable later.
- **No silent magic.** When Nix App Center cannot tell where the configuration
  lives, it shows the snippet to paste and stops there.
- **The network is optional.** Flathub, ODRS, Devbox and nixsoftware.org only provide
  metadata (icons, screenshots, ratings, version history). Every call has a
  short timeout and a silent fallback; running and installing always go
  through Nix.

## Architecture

```text
crates/core   all the logic, no UI dependency
crates/gui    GTK 4 and libadwaita front end, written with relm4
crates/cli    text front end over the core
nix/          the nixpkgs recipe, the NixOS module and its test
```

The core models packages and actions as data (Package, Action, actions_for)
so each front end renders the same logic its own way.

## Where the data comes from

Nothing is fetched twice in a row: nix search results, the AppStream file
and Flathub answers are cached on disk ($XDG_CACHE_HOME/nix-app-center), and
every network call has a short timeout and falls back silently.

### Search

```mermaid
flowchart LR
    Q[query] --> NS[nix search<br/>config nixpkgs]
    Q --> FL[nix search<br/>flake inputs and<br/>Preferences flakes]
    Q --> FH[Flathub search<br/>if AppStream not loaded]
    Q --> NSO[nixsoftware.org<br/>search]
    Q --> OD[ODRS ratings]
    NS --> M{one row<br/>per package}
    FL --> M
    AS[(local AppStream)] --> M
    FH --> M
    NSO --> M
    OD --> M
    M --> EV[nix eval: license<br/>and platform]
    EV --> R[Applications /<br/>Other Packages]
    IDX[(installed index)] --> R
```

Each package takes its app identity from the first source that knows it:
the local AppStream data (through the user and community mappings, see
Package identity), then a Flathub hit, then nixsoftware.org. One app id
belongs to one package; a Flathub guess never takes an id the local data
already gave. A package nobody recognizes stays in Other Packages under its
attribute name. Packages that do not build for this machine are dropped.

### App page

```mermaid
flowchart LR
    P[package] --> NIX[nix eval: version,<br/>license, meta, broken,<br/>insecure, maintainers]
    P --> ID{AppStream<br/>identity}
    AS[(local AppStream)] --> ID
    FHA[Flathub API] --> ID
    NSO[nixsoftware.org] --> ID
    ID --> META[name, summary, icon,<br/>screenshots, links,<br/>add-ons, developer]
    NIX --> PAGE[app page]
    META --> PAGE
    ODRS[ODRS reviews] --> PAGE
    DEV[Devbox index:<br/>older versions] --> PAGE
    SIM[nixsoftware.org:<br/>similar apps] --> PAGE
    IDX[(installed index)] --> PAGE
```

AppStream data wins for what describes the app (name, description,
screenshots, links). Nix wins for what runs: the version, whether it is
broken or insecure, the license when AppStream has none. The version list
follows nixpkgs, with Flathub release notes only for versions nixpkgs ships.

### Going back

The History page lists the generations of the system, or of standalone Home
Manager when Nix App Center only writes a home, read straight from the
profile links (/nix/var/nix/profiles/system-N-link). Each successful apply
records, under the number of the generation it made, the manifest and the
configuration's flake.lock ($XDG_DATA_HOME/nix-app-center/history), and the
generation it was applied from: after going back to an older one, the next
apply branches from it, and the page draws that branch beside the line it
left, lane by lane as a git graph does. A generation without that record
follows the one before it. Each row shows what changed from its parent:
apps added, removed and updated, the kernel and the NixOS version, read from
the generation itself. The apps come from its desktop files
(sw/share/applications, home-path/share/applications for Home Manager),
whose store paths give name and version, so a generation another tool made
shows them too; what Nix App Center kept without a desktop file, such as a
command-line tool, comes from the recorded manifest. Picking a generation shows what switching to it changes;
Switch goes through the same confirmation and progress dialog as Undo,
while the "You are here" marker slides to it. Going back switches the
generation (nix-env --switch-generation, then switch-to-configuration
switch as root; a Home Manager generation's activate script), then puts back
what was recorded: otherwise the next apply would bring the newer state
back, since the configuration still says so. A generation another tool made
has nothing recorded: only the system switches, and the dialog says the
next apply undoes it. The user's own files are never rewritten. Right after
an apply that made a new generation, its dialog offers Undo. Only one apply,
update or rollback runs at a time: while one runs, the buttons starting
another are greyed out. Going back to a generation with another kernel or
initrd than /run/booted-system says a restart finishes it, and from a
specialisation, that the default configuration of the generation starts.
Records of generations that are gone are dropped at the next apply.

Closing the progress dialog lets the task go on; a progress bar takes the
place of the Apply button and opens the dialog again. Removing a tried app
and cleaning up the store use the same dialog. Stop works like Ctrl+C: the
steps run as the user (building, downloading, updating a flake) start in
their own process group and get SIGINT. A step run as root, activating
above all, cannot be signalled by the user and must not stop halfway: it
ends, then nothing else runs.

A task started while another runs waits its turn; the progress bar counts
those waiting. Each task's log is saved with its outcome (the newest
twenty, in $XDG_DATA_HOME/nix-app-center/logs), and the History page
opens them, so a failure can be read again later. Before an apply, less
than 5 GB free on the store's disk shows a warning with a way to Storage:
a fixed floor, since what a build needs is not known in advance. The
notification at the end opens the task's dialog again. The Apply button's
tooltip lists the apps the next apply adds or removes, against what the
running generation recorded.

Some nixpkgs packages cannot download their file themselves (requireFile),
often an installer behind a license or a login: the build stops and its
log names the file, its hash type and where to get it. The failed dialog
then links to that page and offers to choose the downloaded file, which
goes into the store under the expected name (nix-store --add-fixed); the
next apply finds it. The name is checked to be a plain file name first.

Opening a .deb, .rpm or AppImage with Nix App Center searches nixpkgs and
Flathub for the app named in the file name, since one of them usually has
it ready for NixOS. The installer itself is never unpacked or run: its
libraries expect another layout, and its dependency names do not map to
nixpkgs.

The daily update check waits while the connection is metered.

The CLI has the same commands (history, go-back N), and the NixOS test in
nix/test-apply.nix runs them with a real nixos-rebuild: it keeps an app,
applies, removes it, goes back and checks the configuration came back.

## What is installed

```mermaid
flowchart LR
    subgraph machine [read from the machine]
        SYS["/run/current-system<br/>system profile"]
        HM[Home Manager<br/>profile]
        NP[nix profile /<br/>nix-env]
        FC[fontconfig cache:<br/>fonts.packages]
        FP[flatpak list]
        AI[AppImage desktop<br/>files]
        EN[enabled modules:<br/>files, then nix eval]
    end
    machine --> IDX[(installed index)]
    IDX --> PILL[pill on tiles,<br/>rows and pages]
    MAN[(kept.json:<br/>apps kept by<br/>Nix App Center)] --> PILL
```

The index says where an app is (system, home, Flatpak, AppImage) and
whether a module brings it; the manifest says whether Nix App Center owns
it. Details follow in What is installed.

## How a Nix machine keeps its software

Nix App Center has to handle every common setup. What matters is where
packages are declared, where they end up once applied, and where the nixpkgs
revision is pinned.

| Setup | Declared in | Ends up in | nixpkgs pinned by | Apply | Update nixpkgs |
| --- | --- | --- | --- | --- | --- |
| NixOS, flake | environment.systemPackages | /run/current-system/sw | flake.lock of the system flake | nixos-rebuild switch --flake dir#host | nix flake update nixpkgs --flake dir, then apply |
| NixOS, channels | environment.systemPackages | /run/current-system/sw | root channel nixos | nixos-rebuild switch | nixos-rebuild switch --upgrade |
| NixOS user packages | users.users.NAME.packages | /etc/profiles/per-user/NAME | same as the system | same as the system | same as the system |
| Home Manager as a NixOS module | home-manager.users.NAME home.packages | /etc/profiles/per-user/NAME or ~/.nix-profile | the system nixpkgs or its own | same as the system | same as the system |
| Home Manager standalone, flake | home.packages | ~/.nix-profile | ~/.config/home-manager/flake.lock | home-manager switch --flake dir | nix flake update nixpkgs --flake dir, then apply |
| Home Manager standalone, channels | home.packages | ~/.nix-profile | user channels | home-manager switch | nix-channel --update, then apply |
| nix profile, nix-env | imperative | ~/.nix-profile | per package | none | nix profile upgrade |
| nix run, nix shell (Try) | nothing | store only, no GC root | the configuration's nixpkgs | none | none |

Facts that hold without evaluating anything:

- A profile is a store path whose references are the packages in it, through
  buildEnv layers (user-environment, home-manager-path, system-path). The
  store path name of a package gives its pname and version.
- nixos-version --json gives the nixpkgs revision the system was built from.
- A flake.lock holds every transitive input. The node whose locked rev
  matches that revision tells the branch it follows and whether it is a
  direct input of the root flake (updatable there) or comes through another
  flake (updated in that flake).
- A store path no GC root reaches is dead. nix store delete removes dead
  paths only, so deleting a tried app never breaks the system. With
  keep-outputs and keep-derivations set, the deriver .drv goes with its
  outputs.

## Reading the configuration

The layout is detected by scanning text, never by parsing Nix
(crates/core/src/config_layout.rs): NixOS flake, NixOS with channels, Home
Manager as a flake or standalone, or unknown. The host is the
nixosConfigurations entry named like the machine, whatever its case.
A flake that declares its hosts in another file, as flake-parts setups do,
gets the machine's name, the host nixos-rebuild assumes too.
Preferences can override the folder and the host, and check the result with
Nix itself. NIX_APP_CENTER_CONFIG_DIR overrides the folder too; the tests use
it so they never touch /etc/nixos.

Nix App Center writes nix-app-center-home.nix and nix-app-center-system.nix from
its manifest, kept.json. On NixOS both are imported from the imports list of
configuration.nix; a flake without configuration.nix gets them in the
modules list of flake.nix, never in its own imports list, which holds
flake-parts modules. When Home Manager is a NixOS module, the home file
wraps its content in home-manager.users.NAME; without Home Manager it fills
users.users.NAME.packages. In a git repository the files are added with
git add --intent-to-add, or a flake would not see them.

Files the user cannot write go through one pkexec call, so the password is
asked once per change: the content travels inside the script, each file goes
through mktemp in its own folder, and root runs with the system PATH only.
The Nix files are written before the manifest, so a refused password leaves
everything as it was.

A plain kept app is one entry of the aggregated package list. An app with
its own Nix (advanced editor, module, option) gets its own module region,
between nix-app-center:begin and nix-app-center:end markers. Each region is a
separate module, so two blocks defining the same option merge instead of
clashing. The advanced editor checks syntax on every keystroke
(nix-instantiate --parse, about 50 ms) and offers a dry build on demand.

## Applying

An apply is a list of steps run in order, stopping at the first failure; an
update is two: refresh the lock or channel, then apply. A step starting with
sudo runs through pkexec, so the password prompt is graphical; pkexec gets a
SHELL listed in /etc/shells, or it refuses.

A NixOS flake switch is split in two. nixos-rebuild build runs as the user in
a fresh private folder, then root only activates the result (nix-env sets
the system profile, switch-to-configuration switches to it). Root can read
neither a git repository it does not own nor the user's credentials, so
building as root fails on a configuration kept in a private repository. The
result is checked to be a plain store path before root runs anything from
it.

Flake inputs that point to a local folder (git+file, path) are passed again
with --override-input, so the build uses the files on disk, uncommitted
changes included. That covers a small /etc/nixos flake importing the real
configuration from the home folder. Setups the detection cannot guess can
set their own apply command in Preferences.

Progress comes from --log-format internal-json (crates/core/src/progress.rs):
copy and build activities carry done and expected counts, which give the
percentage, and the time left extrapolates once five percent is done.
Evaluation and activation report no counts, so the bar pulses there. Plain
text logs (a custom command, Home Manager) are counted from their "these N
paths will be fetched" and "copying path" lines. The last error line of a
failure becomes the message shown.

Every change to the configuration leaves a marker in the data folder, and a
successful apply removes it: while it is there, an Apply Changes button shows
at the foot of the sidebar, on every page. A closed dialog keeps working and a desktop notification reports
the end when the app is not in front.

Before switching, Nix App Center shows what changes. NixOS (flake or
channels) and Home Manager build first, as the user, into a result outside
the configuration; nix store diff-closures then compares it with
/run/current-system or the current Home Manager generation. The dialog
lists updated, added and removed packages, apps the user has or keeps
first, with the size difference; rebuilt packages are only counted. A
kernel or initrd different from /run/booted-system's asks for a restart, and
a system change says it touches every user. Cancel leaves the running
system as it is, and the build stays in the store until the next cleanup,
so applying again does not rebuild. Closing the dialog while it asks counts
as Cancel. Preferences turns the review off.

A channel update runs nix-channel --update as root first, then builds;
Cancel then runs nix-channel --rollback, so the channel is back where it
was. When the user build hits a file only root reads, the step runs as root
as before, without the review, and the log says so. A custom apply command
runs as it is and the dialog says it cannot be shown first. A build that
fails with No space left on device points to the Storage page.

## What is installed

```mermaid
flowchart LR
    subgraph machine [read from the machine]
        SYS["/run/current-system<br/>system profile"]
        HM[Home Manager<br/>profile]
        NP[nix profile /<br/>nix-env]
        FC[fontconfig cache:<br/>fonts.packages]
        FP[flatpak list]
        AI[AppImage desktop<br/>files]
        EN[enabled modules:<br/>files, then nix eval]
    end
    machine --> IDX[(installed index)]
    IDX --> PILL[pill on tiles,<br/>rows and pages]
    MAN[(kept.json:<br/>apps kept by<br/>Nix App Center)] --> PILL
```

The index says where an app is (system, home, Flatpak, AppImage) and
whether a module brings it; the manifest says whether Nix App Center owns
it. Details follow in What is installed.

## How a Nix machine keeps its software

Nix App Center has to handle every common setup. What matters is where
packages are declared, where they end up once applied, and where the nixpkgs
revision is pinned.

| Setup | Declared in | Ends up in | nixpkgs pinned by | Apply | Update nixpkgs |
| --- | --- | --- | --- | --- | --- |
| NixOS, flake | environment.systemPackages | /run/current-system/sw | flake.lock of the system flake | nixos-rebuild switch --flake dir#host | nix flake update nixpkgs --flake dir, then apply |
| NixOS, channels | environment.systemPackages | /run/current-system/sw | root channel nixos | nixos-rebuild switch | nixos-rebuild switch --upgrade |
| NixOS user packages | users.users.NAME.packages | /etc/profiles/per-user/NAME | same as the system | same as the system | same as the system |
| Home Manager as a NixOS module | home-manager.users.NAME home.packages | /etc/profiles/per-user/NAME or ~/.nix-profile | the system nixpkgs or its own | same as the system | same as the system |
| Home Manager standalone, flake | home.packages | ~/.nix-profile | ~/.config/home-manager/flake.lock | home-manager switch --flake dir | nix flake update nixpkgs --flake dir, then apply |
| Home Manager standalone, channels | home.packages | ~/.nix-profile | user channels | home-manager switch | nix-channel --update, then apply |
| nix profile, nix-env | imperative | ~/.nix-profile | per package | none | nix profile upgrade |
| nix run, nix shell (Try) | nothing | store only, no GC root | the configuration's nixpkgs | none | none |

Facts that hold without evaluating anything:

- A profile is a store path whose references are the packages in it, through
  buildEnv layers (user-environment, home-manager-path, system-path). The
  store path name of a package gives its pname and version.
- nixos-version --json gives the nixpkgs revision the system was built from.
- A flake.lock holds every transitive input. The node whose locked rev
  matches that revision tells the branch it follows and whether it is a
  direct input of the root flake (updatable there) or comes through another
  flake (updated in that flake).
- A store path no GC root reaches is dead. nix store delete removes dead
  paths only, so deleting a tried app never breaks the system. With
  keep-outputs and keep-derivations set, the deriver .drv goes with its
  outputs.

## Reading the configuration

The layout is detected by scanning text, never by parsing Nix
(crates/core/src/config_layout.rs): NixOS flake, NixOS with channels, Home
Manager as a flake or standalone, or unknown. The host is the
nixosConfigurations entry named like the machine, whatever its case.
A flake that declares its hosts in another file, as flake-parts setups do,
gets the machine's name, the host nixos-rebuild assumes too.
Preferences can override the folder and the host, and check the result with
Nix itself. NIX_APP_CENTER_CONFIG_DIR overrides the folder too; the tests use
it so they never touch /etc/nixos.

Nix App Center writes nix-app-center-home.nix and nix-app-center-system.nix from
its manifest, kept.json. On NixOS both are imported from the imports list of
configuration.nix; a flake without configuration.nix gets them in the
modules list of flake.nix, never in its own imports list, which holds
flake-parts modules. When Home Manager is a NixOS module, the home file
wraps its content in home-manager.users.NAME; without Home Manager it fills
users.users.NAME.packages. In a git repository the files are added with
git add --intent-to-add, or a flake would not see them.

Files the user cannot write go through one pkexec call, so the password is
asked once per change: the content travels inside the script, each file goes
through mktemp in its own folder, and root runs with the system PATH only.
The Nix files are written before the manifest, so a refused password leaves
everything as it was.

A plain kept app is one entry of the aggregated package list. An app with
its own Nix (advanced editor, module, option) gets its own module region,
between nix-app-center:begin and nix-app-center:end markers. Each region is a
separate module, so two blocks defining the same option merge instead of
clashing. The advanced editor checks syntax on every keystroke
(nix-instantiate --parse, about 50 ms) and offers a dry build on demand.

## Applying

An apply is a list of steps run in order, stopping at the first failure; an
update is two: refresh the lock or channel, then apply. A step starting with
sudo runs through pkexec, so the password prompt is graphical; pkexec gets a
SHELL listed in /etc/shells, or it refuses.

A NixOS flake switch is split in two. nixos-rebuild build runs as the user in
a fresh private folder, then root only activates the result (nix-env sets
the system profile, switch-to-configuration switches to it). Root can read
neither a git repository it does not own nor the user's credentials, so
building as root fails on a configuration kept in a private repository. The
result is checked to be a plain store path before root runs anything from
it.

Flake inputs that point to a local folder (git+file, path) are passed again
with --override-input, so the build uses the files on disk, uncommitted
changes included. That covers a small /etc/nixos flake importing the real
configuration from the home folder. Setups the detection cannot guess can
set their own apply command in Preferences.

Progress comes from --log-format internal-json (crates/core/src/progress.rs):
copy and build activities carry done and expected counts, which give the
percentage, and the time left extrapolates once five percent is done.
Evaluation and activation report no counts, so the bar pulses there. Plain
text logs (a custom command, Home Manager) are counted from their "these N
paths will be fetched" and "copying path" lines. The last error line of a
failure becomes the message shown.

Every change to the configuration leaves a marker in the data folder, and a
successful apply removes it: while it is there, an Apply Changes button shows
at the foot of the sidebar, on every page. A closed dialog keeps working and a desktop notification reports
the end when the app is not in front.

Before switching, Nix App Center shows what changes. A NixOS flake and Home
Manager (flake or not) build first, as the user, into a result outside the
configuration; nix store diff-closures then compares it with
/run/current-system or the current Home Manager generation. The dialog
lists updated, added and removed packages, apps the user has or keeps
first, with the size difference; rebuilt packages are only counted. A
kernel or initrd different from /run/booted-system's asks for a restart, and
a system change says it touches every user. Cancel leaves the running
system as it is, and the build stays in the store until the next
cleanup, so applying again does not rebuild. Closing the dialog while it asks counts as Cancel. NixOS on
channels and a custom apply command run as before, without the review:
building a channel system as the user could miss files only root reads, and
an update moves the channel before anything is built. Preferences turns the
review off.

## The window

The pages sit in a sidebar (an AdwOverlaySplitView), with the count of
pending updates beside Updates and System Settings at the bottom. Only a
click or Enter on a row changes the page: a resize can move a list's
selection, and the sidebar puts it back on the page shown. App and category
pages open in a navigation view beside the sidebar, which stays. What
belongs to the whole app lives in the sidebar too, so app pages keep it: the
search field at the top, the main menu in its header, Apply Changes and the
task progress at its foot. The content header only holds the page: back,
title and the page's own toggle. Search results show in Explore and follow
the typing after a short delay; answers for an older query are dropped.
Ctrl+F focuses the field, opening a folded sidebar. Explore
has a second, end-side split view: Your Configuration shows the host name,
the NixOS version and generation, what waits to be applied (from the
recorded generation, as in the apply dialog) with Apply, and the last three
generations with a way to History. It reads that state again every two
seconds while it shows, and redraws only when it changed. Only one
libadwaita breakpoint applies at a time: under 1060sp the configuration
folds behind a header button, under 760sp the sidebar folds too.

An app's page draws the last six versions of the devbox index on a line
(the legend shows only when both kinds of node do),
oldest first: filled when cache.nixos.org has the build, the running one in
green, the held one and the configuration's one named. Picking a version
holds the app there, as the version dialog does. What Nix App Center Writes
shows the list item config_gen writes for the app, its kept entry or the
one keeping it would add, so the line shown is the line written; apps with
their own blocks and apps another configuration installs have none.

## System settings

The sidebar opens System Settings: the options the NixOS configuration
declares itself, whatever their name (my.*, custom.*…), read with one eval
each time the page opens, so a new option shows without a change to Nix App
Center. An option is the user's when every file declaring it belongs to the
configuration: with a flake, under the store path of the flake or of an input
overridden from a local folder (nix flake archive --json gives them); without
a flake, outside /nix, since nixpkgs and channels live there. A module of
another flake imported as an attribute set counts as the file importing it:
the module system gives no other location. Booleans, enums, strings, numbers
and lists of strings can be edited; other types are shown read-only. The
sidebar has one entry per group of the namespace most options share (my.boot,
my.desktop…), and one per other namespace (programs…); each row
is titled by the first paragraph of the option's description, and enums of up
to six values show as buttons. Changes wait in a bar at the bottom until
Apply and Rebuild.

Only the settings changed in the page go to nix-app-center-settings.nix, next
to the other generated files. nix-app-center-system.nix imports it, so it
needs no line in the user's files: once Nix App Center is attached, saving
settings never asks to edit them again.

A setting another file defines with a plain assignment (custom.nix, the host)
can still be changed: the page writes it with lib.mkForce and a "# replaces
custom.nix" comment, and the user's file stays as it is. The comment is how
the page knows what it replaces later, since the module system drops the
definitions a forced one beats. Reset removes the line and the file's value
comes back. A setting the file already forces (lib.mkForce or a lower
priority) stays greyed out with the file's name: forcing it twice would fail
the build. Editing the user's file in place was ruled out: it is hand
written, and rewriting it safely needs the position of each definition,
which the module system does not give. When the eval fails, for example on an option the locked
input does not have yet, the page shows Nix's error and offers to update the
inputs.

## What is installed

One index answers for tiles, search rows and app pages
(crates/core/src/installed.rs). It is read at most every five seconds, and
again after each apply, which also redraws every pill on screen. It reads:

- the references of each profile, so command line tools, fonts and themes
  count; fonts.packages come from the fontconfig cache file, since they stay
  out of the system profile;
- the desktop files of the profiles, for the names apps go by (steam ships
  steam.desktop but resolves to steam-unwrapped);
- flatpak list, and desktop files in ~/.local/share/applications that run an
  AppImage (crates/core/src/foreign.rs).

An app matches by pname, desktop file name or Flathub app id. A nested
attribute such as haskellPackages.Obsidian must match the version too, or
every package named like an installed app would match.

Whether an app comes from a module is first read from the files: any
X.enable not set to false in the .nix files of the configuration and of its
local inputs. That guess is instant and works on a configuration that does
not evaluate. Nix then evaluates which of those names are really enabled, in
the background, and the answer is cached until a file changes
(crates/core/src/enabled.rs).

An app installed but not kept by Nix App Center is looked up in the user's
files: the line listing it in a packages or systemPackages definition, lists
combined with ++ and with pkgs; included. Its page names the file and line
and offers Take Over: the app is kept, and the user deletes their own line.
The trash button removes only what Nix App Center can: a kept app, a nix
profile or nix-env install, a Flatpak, an AppImage (after naming both files
it deletes), a tried app.

When the installed version is neither the nixpkgs one nor an older one
waiting for an apply, the configuration changes the app, usually with an
overlay: the page says so, and Updates leaves it alone.

Removing a tried app deletes its dead closure, minus what other tried apps
need and minus anything a dead path outside that set still refers to.

## Keeping an app

A kept app is installed in the user's home, in the system packages, through
its NixOS module (X.enable = true in its system block) or through its Home
Manager module (the same line in its home block). A module counts when its
package option defaults to the package (programs.steam.package = pkgs.steam)
or when it is named after it (programs.gamemode); Home Manager's options come
from its docs-json package. When the app has a module, Add to Configuration
asks where and how first, waiting a few seconds at most for the lookup, so
the choice is made once. Installation Options changes it later; the module
offered follows the place, NixOS for everyone, Home Manager for the home.
Custom blocks say more than a mode and are left alone.

Build options are the boolean arguments of the package recipe (withQt5 ?
true in vlc), read from the file meta.position points to, since Nix gives the
argument names but not their defaults. They only show for an app kept as a
plain package: a module installs its own build. Changing one builds the app
locally, since the binary cache only holds the default build.

Holding a version takes the app from another nixpkgs revision. The hold
records that revision, the hash of its tarball and the day it started; the
generated file imports each held revision once:

```nix
nixpkgs-cf5e76507c6e = import (builtins.fetchTarball {
  url = "https://github.com/NixOS/nixpkgs/archive/<rev>.tar.gz";
  sha256 = "<hash>";
}) {
  config = lib.filterAttrs (_: v: v != null) pkgs.config;
  system = pkgs.stdenv.hostPlatform.system;
};
```

fetchTarball works with flakes and channels without editing flake.nix; pure
evaluation needs the hash, computed once with nix-prefetch-url --unpack.
Passing pkgs.config whole fails, since its unset options are null and no
longer type check. Overlays of the main nixpkgs do not apply to the held one.
Held apps leave Updates, and their page warns that they get no security
updates, more strongly after 30 days.

The versions to choose from come from the Devbox package index
(search.devbox.sh): each one with the nixpkgs revision that shipped it, and
a request to cache.nixos.org says whether it downloads or builds. Only the
package name is sent. When nixos-unstable has a newer version, the page
offers it as a hold at the unstable revision.

A proprietary app, or one nixpkgs marks insecure, is kept only once the user
allows it: Add to Configuration, a hold, build options and the Nix editor all
ask first, and the answer is stored on the kept app (allow_unfree,
allow_insecure). Allow All Proprietary Apps in Preferences stops the
question for proprietary apps, never for insecure ones. No question either
when the configuration's own nixpkgs already accepts the app: its page
evaluates meta.available of the app in the pkgs of the scope it would go to
(Home Manager's own pkgs only tell whether allowUnfree is on), and then
nothing is written. The allowance never
touches the global nixpkgs.config, where an allowUnfreePredicate written by
both the user and Nix App Center would silently replace one another.
Instead the app is taken from a nixpkgs instance that allows it, imported
like a held revision:

```nix
nixpkgs-unfree = import pkgs.path {
  config = lib.filterAttrs (_: v: v != null) pkgs.config // { allowUnfree = true; };
  system = pkgs.stdenv.hostPlatform.system;
};
```

allowUnfree, not a predicate on the app's name, because an app pulls
proprietary dependencies too (steam needs steam-unwrapped). An app kept
through its module reads pkgs.X, so an overlay replaces it with the allowed
one; nixpkgs.overlays merge, unlike the predicate. When Home Manager runs as
a NixOS module, the overlay is written for the system, and for the user too
when home-manager.useGlobalPkgs is off, since Home Manager then builds its
own pkgs. Overlays of the main nixpkgs do not apply to the allowed instance.
An apply that fails because a kept app turned proprietary or insecure says
which one and where to allow it.

## Package identity

nixpkgs and Flathub have no official mapping. Nix App Center matches them in
this order: the user overlay ($XDG_DATA_HOME/nix-app-center/app-mapping.json,
filled by Wrong App?), the community overlay
(crates/core/src/data/app_mapping.json), then name heuristics. A heuristic
key is dropped when an overlay pins that attribute to another app (nixpkgs
moonlight is a Discord client, not the game streaming app). When several
attributes share one AppStream entry (gimp, gimp3), only the best ranked one
takes the app identity.

nixsoftware.org curates apps by nixpkgs attribute. It fills what the
AppStream data misses, never overrides it: a search result neither the local
database nor Flathub recognizes takes its name and logo from there, and so
does a details page. Its Similar Apps section lists that site's suggestions
nixpkgs has for this machine. Every request names the app in its User-Agent,
as the site asks.

AppStream data comes from Flatpak's local appstream.xml.gz when Flatpak is
installed, else from the same file downloaded from Flathub and refreshed in
the background once a day. It loads in a background thread at startup; a
details page waits for it, bounded, because it holds what the REST API lacks
(add-ons, apps by the same developer).

The version section follows nixpkgs, not Flathub. Flathub's release list
starts at the release equal to the nixpkgs version, so releases Nix cannot
install are left out; without such a release, the history comes from the
Devbox index. Add-ons have no nixpkgs attribute: opening one searches
nixpkgs for its name, preferring the parent's package set (gimpPlugins for
gimp).

## Search

Search runs nix search on the configuration's nixpkgs revision, plus, side by
side, the GitHub, GitLab and sourcehut inputs of its flake.lock (nixpkgs and
plumbing aside) and the flakes added in Preferences. Packages from an input
are written as inputs.NAME.packages.SYSTEM.ATTR, so the configuration must
pass inputs through specialArgs; flakes added in Preferences are written as
builtins.getFlake with a locked revision instead, which needs no change to
the flake. Names coming from other flakes are written only when they are
plain identifiers, since they end up in Nix run as root.

A flake can declare a binary cache in its nixConfig. Nix ignores it unless
the user is trusted, so an app from such a flake builds locally. Adding the
flake in Preferences offers its cache, and so does the page of an app the
official cache has no build of: a dialog names the flake, the server and its
keys, and only on consent writes
nix.settings.substituters and trusted-public-keys in their own region of
the system file. NixOS merges these lists, so cache.nixos.org stays. The
server must be plain https and the keys plain base64, since both end up in
Nix. Preferences lists the caches written this way, each removable. Without
NixOS the dialog only shows the nix.conf lines for an administrator.

Results then get their license and platform from one evaluation for the
whole page. Packages that do not build for this machine
(lib.meta.availableOn) are hidden, so an ARM computer never lists x86 only
software.

NixOS options, Home Manager options and the modules searched flakes ship
are listed too. Setting one writes NAME = VALUE; in its own module region,
in the system or home file. The name must be a plain attribute path; the
value is the user's own Nix.

## Updates

Updates reads the nixpkgs revision the system runs, finds its branch in the
configuration's flake.lock, asks nix flake metadata for the branch head and
evaluates the versions the head ships for the installed apps. Updating moves
the pin and applies. When nixpkgs comes through another flake input, Nix App
Center says which one and leaves it. Without a managed configuration
(other Linux distributions), it compares the apps of ~/.nix-profile and
updates with nix profile upgrade.

Updates also lists the other inputs of the configuration's flake and of
its local inputs (a small /etc/nixos importing the real configuration
through git+file): one row per direct input, with the date of its locked
revision and, from nix flake metadata on the same branch or tag, whether a
newer one exists. Inputs that follow another and local inputs are left
out. Update and Update All run nix flake update NAME… --flake DIR in the
flake holding each input (as root only when its flake.lock is root's), then
apply. When nixpkgs itself comes through such a local input, it is updated
in that flake, not refused. Home Manager on another release than nixpkgs
(release-25.11 against nixos-26.05, or a release against unstable) gets a
warning: the fix is in flake.nix, which Nix App Center does not edit.

When a newer NixOS release exists, Updates offers to switch to it. For a
flake, the flake.nix holding nixpkgs (the local input one when /etc/nixos
imports it) gets its nixos-YY.MM and release-YY.MM branches moved, after a
backup next to it; the dialog lists each changed line. nixpkgs and the
inputs that followed the old release are then updated and the configuration
applied, with the usual review. If anything fails or the review is
cancelled, flake.nix and flake.lock are written back. On channels the nixos
channel moves before nixos-rebuild switch --upgrade; going back is the
History page then. system.stateVersion is never touched, and the dialog says
why.

## Storage

The Storage page reads every store path once (nix path-info --all --json) and
the GC roots, then walks the reference graph in memory. Each path counts in
the first category that reaches it, so the chart adds up to the store: the
current system, user environments, running programs, old generations,
development (other roots, and build inputs keep-outputs keeps alive), tried
apps, and garbage, which is only what nothing keeps alive. A generation's
figure is what only it reaches.
Delete Old Generations first deletes the old generations of the user's
profiles (nix-env --delete-generations old), then runs
nix-collect-garbage --delete-old as root: root only reaches its own profiles
and the system's, not the user's Home Manager and profile generations the
figure counts, and the store is walked once.

Why Is It Here?, in the Installed page, asks nix-store --query --roots for its paths and groups the
roots: generations by number, the running system, the user profile, running
programs. nix why-depends then shows the chain from /run/current-system.

Deduplicate runs nix-store --optimise as root and only shows when
auto-optimise-store is off. Clean Up Automatically writes nix.gc.automatic
(weekly, older than 30 days) and nix.optimise.automatic into the generated
file. When the user's own configuration already sets nix.gc, the switch is
read only, since two definitions would conflict.

## Integration

- Settings live in $XDG_CONFIG_HOME/nix-app-center/settings.json. Reading
  reviews is anonymous; a random id is only used to post one.
- The GNOME Shell search provider answers from the local AppStream database
  only, so it never waits on the network.
- nixpkg://ATTR links, the Install button of nixsoftware.org, open the app
  page of ATTR. Only plain attrs are accepted, and the link never installs
  anything by itself.
- Nix App Center is single instance: on its own page, Try and Open would only
  raise the window already open, so they say so instead.
- A welcome tour opens on first launch and stays in the main menu.
- Translations use gettext, driven by the system locale like GNOME Software.
  Core strings shown in the UI are marked with n_() and translated where
  they are displayed.
- cargo run -p nix-app-center-gui --features dev-gallery adds a Gallery page: the
  parts of the design system, then labeled scenarios opening the real views.
  It is absent from release builds.
