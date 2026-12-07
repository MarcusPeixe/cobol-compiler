{
  description = "COBOL Compiler";

  inputs = {
    # nixpkgs for darwin
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    # flake-utils to simplify multiple systems
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { nixpkgs, flake-utils, ... }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
        marsHeadless = pkgs.writeShellScriptBin "Mars" ''
          if [ "$#" -gt 0 ]; then
            exec ${pkgs.jre}/bin/java \
              -Djava.awt.headless=true \
              -Dapple.awt.UIElement=true \
              -jar ${pkgs.mars-mips}/share/java/mars/Mars.jar "$@"
          else
            exec ${pkgs.mars-mips}/bin/Mars
          fi
        '';
      in
      {
        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            rustc
            cargo
            rust-analyzer
            clippy
            rustfmt
            typst
            marsHeadless
          ];
        };
      });
}
