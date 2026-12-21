# Builds Nix App Center from this tree with the nixpkgs recipe, without flakes:
#   (import (builtins.fetchTarball "https://github.com/SPTApyo/nix-app-center/archive/main.tar.gz") { inherit pkgs; })
{
  pkgs ? import <nixpkgs> { },
}:

(pkgs.callPackage ./nix/package.nix { }).overrideAttrs (old: {
  # Only what the build reads, so editing the docs does not rebuild.
  src = pkgs.lib.fileset.toSource {
    root = ./.;
    fileset = pkgs.lib.fileset.unions [
      ./Cargo.toml
      ./Cargo.lock
      ./crates
      ./po
    ];
  };
  cargoDeps = pkgs.rustPlatform.importCargoLock { lockFile = ./Cargo.lock; };
  # The maintainer entry only exists in nixpkgs.
  meta = old.meta // {
    maintainers = [ ];
  };
})
