{
  description = "DaVinci Resolve passive background transcoder and GUI companion (resolve-flow)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = nixpkgs.legacyPackages.${system};

        runtimeLibs = with pkgs; [
          wayland
          libxkbcommon
          libGL
          vulkan-loader
          xorg.libX11
          xorg.libXcursor
          xorg.libXi
          xorg.libXrandr
          fontconfig
          dbus
          openssl
          ffmpeg
        ];

        resolve-flow = pkgs.rustPlatform.buildRustPackage {
          pname = "resolve-flow";
          version = "0.1.0";

          src = ./.;

          cargoLock = {
            lockFile = ./Cargo.lock;
          };

          nativeBuildInputs = with pkgs; [
            pkg-config
            makeWrapper
          ];

          buildInputs = runtimeLibs;

          postInstall = ''
            mkdir -p $out/share/applications
            cat <<EOF > $out/share/applications/resolve-flow.desktop
[Desktop Entry]
Name=DaVinci Resolve Flow
GenericName=Media Watcher & Transcoder
Comment=Automated background media transcoder and watcher for DaVinci Resolve
Exec=$out/bin/resolve-flow gui
Icon=video-x-generic
Terminal=false
Type=Application
Categories=AudioVideo;Video;Utility;
Keywords=davinci;resolve;transcode;ffmpeg;prores;dnxhr;

Actions=WatchDaemon;

[Desktop Action WatchDaemon]
Name=Run Background Watcher Daemon
Exec=$out/bin/resolve-flow watch
EOF

            wrapProgram $out/bin/resolve-flow \
              --prefix PATH : ${pkgs.lib.makeBinPath [ pkgs.ffmpeg ]} \
              --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath runtimeLibs}
          '';
        };

      in
      {
        packages.default = resolve-flow;
        packages.resolve-flow = resolve-flow;

        apps.default = flake-utils.lib.mkApp {
          drv = resolve-flow;
          name = "resolve-flow";
        };

        devShells.default = pkgs.mkShell {
          inputsFrom = [ resolve-flow ];
          packages = with pkgs; [
            rustc
            cargo
            rustfmt
            clippy
            ffmpeg
          ];
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
        };
      }
    );
}
