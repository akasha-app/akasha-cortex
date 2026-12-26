{
  description = "Local associative memory for agents";

  # CI pushes main's builds here. Nix asks before trusting a flake's
  # substituter, so this offers the cache rather than imposing it.
  nixConfig = {
    extra-substituters = [ "https://akasha-cortex.cachix.org" ];
    extra-trusted-public-keys = [
      "akasha-cortex.cachix.org-1:L9szfgb42ngrHfmG8RV79ewWTfUgsbQIPY0dpOCjxnU="
    ];
  };

  inputs = {
    nixpkgs.url = "https://channels.nixos.org/nixos-unstable/nixexprs.tar.xz";
    rust-overlay = {
      url = "git+https://github.com/oxalica/rust-overlay?shallow=1";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    crane.url = "github:ipetkov/crane";
    nix-github-release = {
      url = "github:lambdalisue/nix-github-release/v0.1.3";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      crane,
      nix-github-release,
      ...
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f system);
      runtimeFor =
        pkgs: target:
        let
          sources = builtins.fromJSON (builtins.readFile ./scripts/runtime.json);
          fetch = key: pkgs.fetchurl sources.${key};
          archive = fetch target;
        in
        pkgs.runCommand "onnxruntime-static-1.31.0" { nativeBuildInputs = [ pkgs.xz ]; } ''
          mkdir -p "$out"
          xz -dc --format=raw --lzma2=dict=64MiB ${archive} | tar -xf - -C "$out" libonnxruntime.a
          cp ${fetch "LICENSE"} "$out/LICENSE"
          cp ${fetch "ThirdPartyNotices.txt"} "$out/ThirdPartyNotices.txt"
        '';
      pkgsFor =
        system:
        import nixpkgs {
          inherit system;
          overlays = [ (import rust-overlay) ];
        };
    in
    {
      packages = forAllSystems (
        system:
        let
          pkgs = pkgsFor system;
          inherit (pkgs) lib;
          rust = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          craneLib = (crane.mkLib pkgs).overrideToolchain (_: rust);
          # The tag this flake was fetched at, from VERSION; see
          # github:lambdalisue/nix-github-release.
          version = nix-github-release.lib.version { inherit self; };
          build = {
            pname = "akasha-cortex";
            # Cargo.toml's placeholder, so the dependency layer stays cached
            # across releases; the package itself is stamped with the version.
            version = "0.0.0";
            src = lib.fileset.toSource {
              root = ./.;
              fileset = lib.fileset.unions [
                ./Cargo.toml
                ./Cargo.lock
                ./src
                ./crates
                ./skills
                ./notices
                ./LICENSE
              ];
            };
            cargoExtraArgs = "--locked -p akasha-cortex --bin akasha-cortex --features local-search";
            ORT_LIB_PATH = runtimeFor pkgs pkgs.stdenv.hostPlatform.rust.rustcTarget;
            ORT_PREFER_DYNAMIC_LINK = "0";
            strictDeps = true;
            buildInputs = lib.optionals pkgs.stdenv.hostPlatform.isDarwin [ pkgs.libiconv ];
            # The tests run in CI and with `just test`.
            doCheck = false;
          };
          akasha-cortex = craneLib.buildPackage (
            nix-github-release.lib.stampCargo { inherit pkgs version; } (
              build
              // {
                cargoArtifacts = craneLib.buildDepsOnly build;
                postInstall = ''
                  mkdir -p "$out/share/akasha-cortex"
                  cp -R skills LICENSE "$out/share/akasha-cortex/"
                  mkdir -p "$out/share/akasha-cortex/onnxruntime"
                  cp notices/* "$out/share/akasha-cortex/onnxruntime/"
                  cp "$ORT_LIB_PATH"/{LICENSE,ThirdPartyNotices.txt} "$out/share/akasha-cortex/onnxruntime/"
                '';
                meta.mainProgram = "akasha-cortex";
              }
            )
          );
        in
        {
          inherit akasha-cortex;
          default = akasha-cortex;
        }
      );

      devShells = forAllSystems (
        system:
        let
          pkgs = pkgsFor system;
          rust = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
        in
        {
          # Builds for macOS on Linux: `just darwin` and the release. Apple's
          # SDK is an input of the build alone; nothing of it is shipped.
          cross = pkgs.mkShell {
            packages = [
              (rust.override { targets = [ "aarch64-apple-darwin" ]; })
              pkgs.cargo-zigbuild
              pkgs.just
              pkgs.llvm # llvm-otool, to see what a binary links
              pkgs.perl # Release stamping
            ];
            # What rustc targets by default; C sources follow it too.
            MACOSX_DEPLOYMENT_TARGET = "11.0";
            ORT_LIB_PATH = runtimeFor pkgs "aarch64-apple-darwin";
            ORT_PREFER_DYNAMIC_LINK = "0";
            SDKROOT = pkgs.runCommand "macos-sdk-26.1" { } ''
              mkdir -p "$out"
              tar -xJf ${
                pkgs.fetchurl {
                  url = "https://github.com/joseluisq/macosx-sdks/releases/download/26.1/MacOSX26.1.sdk.tar.xz";
                  sha256 = "beee7212d265a6d2867d0236cc069314b38d5fb3486a6515734e76fa210c784c";
                }
              } -C "$out" --strip-components=1
            '';
          };
          default = pkgs.mkShell {
            ORT_LIB_PATH = runtimeFor pkgs pkgs.stdenv.hostPlatform.rust.rustcTarget;
            ORT_PREFER_DYNAMIC_LINK = "0";
            packages = [
              rust
              pkgs.just
              pkgs.perl # Release stamping
              pkgs.nixfmt
              pkgs.actionlint # Workflow checks
            ]
            ++ pkgs.lib.optionals pkgs.stdenv.hostPlatform.isDarwin [ pkgs.libiconv ];
          };
        }
      );

      formatter = forAllSystems (system: nixpkgs.legacyPackages.${system}.nixfmt);
    };
}
