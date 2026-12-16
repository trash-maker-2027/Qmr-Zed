{
  pkgs,
  system,
  lib,
  stdenv,

  apple-sdk_15,
  darwin,
  darwinMinVersionHook,

  cargo-about,
  cargo-bundle,
  crane,
  rustPlatform,
  rustToolchain,

  copyDesktopItems,
  envsubst,
  fetchFromGitHub,
  makeFontsConf,
  makeWrapper,

  alsa-lib,
  cmake,
  curl,
  fontconfig,
  freetype,
  git,
  glib,
  libdrm,
  libgbm,
  libgit2,
  libglvnd,
  libxcomposite,
  libxdamage,
  libxext,
  libxfixes,
  libxkbcommon,
  libxrandr,
  lld,
  libx11,
  libxcb,
  nodejs_22,
  openssl,
  perl,
  pkg-config,
  protobuf,
  sqlite,
  vulkan-loader,
  wayland,
  xorg,
  zlib,
  zstd,

  withGLES ? false,
  profile ? "release",
  commitSha ? null,
}:
assert withGLES -> stdenv.hostPlatform.isLinux;
let
  mkIncludeFilter =
    root': path: type:
    let
      # note: under lazy-trees this introduces an extra copy
      root = toString root' + "/";
      relPath = lib.removePrefix root path;
      topLevelIncludes = [
        "crates"
        "assets"
        "extensions"
        "release-notes"
        "LICENSE-APACHE"
        "LICENSE-GPL"
        "script"
        "tooling"
        "vendor"
        "Cargo.toml"
        ".config" # nextest?
        ".cargo"
      ];
      firstComp = builtins.head (lib.path.subpath.components relPath);
    in
    builtins.elem firstComp topLevelIncludes;

  corgiPatches = builtins.path {
    path = ../tooling/corgi/patches;
    name = "corgi-patches";
  };
  craneLib = crane.overrideToolchain rustToolchain;
  gpu-lib = if withGLES then libglvnd else vulkan-loader;
  cargoAboutVersion = "0.8.2";
  commonArgs =
    let
      zedCargoLock = builtins.fromTOML (builtins.readFile ../crates/zed/Cargo.toml);
      stdenv' = stdenv;
    in
    rec {
      pname = "qmrzed-editor";
      version =
        zedCargoLock.package.version
        + "-nightly"
        + lib.optionalString (commitSha != null) "+${builtins.substring 0 7 commitSha}";
      src = builtins.path {
        path = ../.;
        filter = mkIncludeFilter ../.;
        name = "source";
      };

      cargoLock = ../Cargo.lock;

      nativeBuildInputs = [
        cmake
        copyDesktopItems
        curl
        perl
        pkg-config
        protobuf
        # Pin cargo-about to 0.8.2. Newer versions don't work with the current license identifiers
        # See https://github.com/zed-industries/zed/pull/44012
        (cargo-about.overrideAttrs (
          new: old: rec {
            version = cargoAboutVersion;

            # nixpkgs' newer cargo-about enables a CLI feature absent in 0.8.2.
            cargoBuildFeatures = [ ];
            cargoCheckFeatures = [ ];

            src = fetchFromGitHub {
              owner = "EmbarkStudios";
              repo = "cargo-about";
              tag = version;
              sha256 = "sha256-cNKZpDlfqEXeOE5lmu79AcKOawkPpk4PQCsBzNtIEbs=";
            };

            cargoHash = "sha256-NnocSs6UkuF/mCM3lIdFk+r51Iz2bHuYzMT/gEbT/nk=";

            # NOTE: can drop once upstream uses `finalAttrs` here:
            # https://github.com/NixOS/nixpkgs/blob/10214747f5e6e7cb5b9bdf9e018a3c7b3032f5af/pkgs/build-support/rust/build-rust-package/default.nix#L104
            #
            # See (for context): https://github.com/NixOS/nixpkgs/pull/382550
            cargoDeps = rustPlatform.fetchCargoVendor {
              inherit (new) src;
              hash = new.cargoHash;
              patches = new.cargoPatches or [ ];
              name = new.cargoDepsName or new.finalPackage.name;
            };
          }
        ))
        rustPlatform.bindgenHook
      ]
      ++ lib.optionals stdenv'.hostPlatform.isLinux [ makeWrapper ]
      ++ lib.optionals stdenv'.hostPlatform.isDarwin [
        # Provides `ld64.lld` for clang's `-fuse-ld=lld`.
        lld
        (cargo-bundle.overrideAttrs (
          new: old: {
            version = "0.6.1-zed";
            src = fetchFromGitHub {
              owner = "zed-industries";
              repo = "cargo-bundle";
              rev = "2be2669972dff3ddd4daf89a2cb29d2d06cad7c7";
              hash = "sha256-cSvW0ND148AGdIGWg/ku0yIacVgW+9f1Nsi+kAQxVrI=";
            };
            cargoHash = "sha256-urn+A3yuw2uAO4HGmvQnKvWtHqvG9KHxNCCWTiytE4k=";

            # NOTE: can drop once upstream uses `finalAttrs` here:
            # https://github.com/NixOS/nixpkgs/blob/10214747f5e6e7cb5b9bdf9e018a3c7b3032f5af/pkgs/build-support/rust/build-rust-package/default.nix#L104
            #
            # See (for context): https://github.com/NixOS/nixpkgs/pull/382550
            cargoDeps = rustPlatform.fetchCargoVendor {
              inherit (new) src;
              hash = new.cargoHash;
              patches = new.cargoPatches or [ ];
              name = new.cargoDepsName or new.finalPackage.name;
            };
          }
        ))
      ];

      buildInputs = [
        curl
        fontconfig
        freetype
        # TODO: need staticlib of this for linking the musl remote server.
        # should make it a separate derivation/flake output
        # see https://crane.dev/examples/cross-musl.html
        libgit2
        openssl
        sqlite
        zlib
        zstd
      ]
      ++ lib.optionals stdenv'.hostPlatform.isLinux [
        alsa-lib
        glib
        libxkbcommon
        wayland
        gpu-lib
        libglvnd
        libx11
        libxcb
        libdrm
        libgbm
        libxcomposite
        libxdamage
        libxext
        libxfixes
        libxrandr
      ]
      ++ lib.optionals stdenv'.hostPlatform.isDarwin [
        apple-sdk_15
        (darwinMinVersionHook "10.15")
      ];

      cargoExtraArgs = "-p zed -p cli --locked --features=zed/runtime_shaders,cli/no-bundled-uninstall";
      postPatch = lib.optionalString withGLES ''
        cat >> .cargo/config.toml <<'EOF'
        [target.'cfg(all(target_os = "linux", target_family = "unix"))']
        rustflags = ["--cfg", "gles"]
        EOF
      '';

      stdenv =
        pkgs:
        let
          base = pkgs.llvmPackages.stdenv;
          addBinTools = old: {
            cc = old.cc.override {
              inherit (pkgs.llvmPackages) bintools;
            };
          };
          custom = lib.pipe base [
            (stdenv: stdenv.override addBinTools)
            pkgs.stdenvAdapters.useMoldLinker
          ];
        in
        if stdenv'.hostPlatform.isLinux then custom else base;

      env = {
        ZSTD_SYS_USE_PKG_CONFIG = true;
        FONTCONFIG_FILE = makeFontsConf {
          fontDirectories = [
            ../assets/fonts/lilex
            ../assets/fonts/ibm-plex-sans
            ../assets/fonts/maple-mono-nf-cn
          ];
        };
        RELEASE_VERSION = version;
        ZED_COMMIT_SHA = lib.optionalString (commitSha != null) "${commitSha}";
        PROTOC = "${protobuf}/bin/protoc";

        CARGO_PROFILE = profile;
        # need to handle some profiles specially https://github.com/rust-lang/cargo/issues/11053
        TARGET_DIR = "target/" + (if profile == "dev" then "debug" else profile);

        # for some reason these deps being in buildInputs isn't enough, the only thing
        # about them that's special is that they're manually dlopened at runtime
        NIX_LDFLAGS = lib.optionalString stdenv'.hostPlatform.isLinux "-rpath ${
          lib.makeLibraryPath [
            gpu-lib
            wayland
          ]
        }";

        NIX_OUTPATH_USED_AS_RANDOM_SEED = "norebuilds";
      }
      // lib.optionalAttrs stdenv'.hostPlatform.isDarwin {
        # Link with lld on Darwin. nixpkgs' classic open-source ld64 fails to insert
        # ARM64 branch thunks for this binary, producing `b(l) ARM64 branch out of range`.
        NIX_CFLAGS_LINK = "-fuse-ld=lld";
      };

      # prevent nix from removing the "unused" wayland/gpu-lib rpaths
      dontPatchELF = stdenv'.hostPlatform.isLinux;

      # TODO: try craneLib.cargoNextest separate output
      # for now we're not worried about running our test suite (or tests for deps) in the nix sandbox
      doCheck = false;

      cargoVendorDir = craneLib.vendorCargoDeps {
        inherit src cargoLock;
      };
    };
  cargoArtifacts = craneLib.buildDepsOnly (
    builtins.removeAttrs commonArgs [ "src" ]
    // {
      dummySrc = craneLib.mkDummySrc {
        inherit (commonArgs) src cargoLock;
        # `scratch` is a local dependency of `cxx-build`, so its API is needed
        # while Crane builds third-party dependencies.
        extraDummyScript = ''
          rm -rf $out/tooling/corgi/patches
          mkdir -p $out/tooling/corgi
          cp --recursive ${corgiPatches} $out/tooling/corgi/patches
        '';
      };
    }
  );
in
craneLib.buildPackage (
  lib.recursiveUpdate commonArgs {
    inherit cargoArtifacts;

    # Expose the crane builder and shared arguments so other derivations (e.g.
    # the docs preprocessor in the devshell) can build sibling workspace crates
    # without duplicating all of the build inputs and environment setup.
    passthru = {
      inherit craneLib commonArgs cargoArtifacts;
    };

    dontUseCmakeConfigure = true;

    # without the env var generate-licenses fails due to crane's fetchCargoVendor, see:
    # https://github.com/zed-industries/zed/issues/19971#issuecomment-2688455390
    # TODO: put this in a separate derivation that depends on src to avoid running it on every build
    preBuild = ''
      # Use the Nix-provided binary without attempting cargo install in the sandbox.
      echo "${cargoAboutVersion}" > script/licenses/cargo-about-version
      ALLOW_MISSING_LICENSES=yes bash script/generate-licenses
      echo nightly > crates/zed/RELEASE_CHANNEL
    '';

    installPhase =
      if stdenv.hostPlatform.isDarwin then
        ''
          runHook preInstall

          pushd crates/zed
          sed -i "s/package.metadata.bundle-nightly/package.metadata.bundle/" Cargo.toml
          export CARGO_BUNDLE_SKIP_BUILD=true
          app_path="$(cargo bundle --profile $CARGO_PROFILE | xargs)"
          popd

          mkdir -p $out/Applications $out/bin
          # QMR Zed expects git next to its own binary
          ln -s ${git}/bin/git "$app_path/Contents/MacOS/git"
          executable=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$app_path/Contents/Info.plist")
          cp $TARGET_DIR/qmrzed "$app_path/Contents/MacOS/$executable"
          cp $TARGET_DIR/cli "$app_path/Contents/MacOS/cli"
          cp LICENSE-APACHE LICENSE-GPL assets/licenses.md "$app_path/Contents/Resources/"
          bundle_icon=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIconFile' "$app_path/Contents/Info.plist")
          cp "$app_path/Contents/Resources/''${bundle_icon%.icns}.icns" "$app_path/Contents/Resources/Document.icns"
          mv "$app_path" $out/Applications/

          # Physical location of the CLI must be inside the app bundle as this is used
          # to determine which app to start
          ln -s "$out/Applications/QMR Zed Nightly.app/Contents/MacOS/cli" $out/bin/qmrzed

          runHook postInstall
        ''
      else
        ''
          runHook preInstall

          mkdir -p $out/bin $out/libexec
          cp $TARGET_DIR/qmrzed $out/libexec/qmrzed-editor
          cp $TARGET_DIR/cli $out/bin/qmrzed
          mkdir -p "$out/share/licenses/qmrzed"
          cp LICENSE-APACHE LICENSE-GPL assets/licenses.md "$out/share/licenses/qmrzed/"

          install -D "crates/zed/resources/app-icon-nightly@2x.png" \
            "$out/share/icons/hicolor/1024x1024@2x/apps/qmrzed.png"
          install -D crates/zed/resources/app-icon-nightly.png \
            $out/share/icons/hicolor/512x512/apps/qmrzed.png

          (
            export DO_STARTUP_NOTIFY="true"
            export APP_CLI="qmrzed"
            export APP_ICON="qmrzed"
            export APP_NAME="QMR Zed Nightly"
            export APP_SCHEME="qmrzed-nightly"
            export APP_ARGS="%U"
            mkdir -p "$out/share/applications"
            ${lib.getExe envsubst} < "crates/zed/resources/zed.desktop.in" > "$out/share/applications/io.github.Sanstoolow0513.QMRZed-Nightly.desktop"
            chmod +x "$out/share/applications/io.github.Sanstoolow0513.QMRZed-Nightly.desktop"
          )

          runHook postInstall
        '';

    # TODO: why isn't this also done on macOS?
    postFixup = lib.optionalString stdenv.hostPlatform.isLinux ''
      wrapProgram $out/libexec/qmrzed-editor --suffix PATH : ${lib.makeBinPath [ nodejs_22 ]}
    '';

    meta = {
      description = "QMR Zed, an independent fork of the Zed code editor";
      homepage = "https://github.com/trash-maker-2027/Qmr-Zed";
      changelog = "https://github.com/trash-maker-2027/Qmr-Zed/releases";
      license = lib.licenses.gpl3Plus;
      mainProgram = "qmrzed";
      platforms = lib.platforms.linux ++ lib.platforms.darwin;
    };
  }
)
