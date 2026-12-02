{
  lib,
  callPackage,
  rustPlatform,
  kdePackages,
  clippy,
  gitMinimal,
  makeWrapper,
  pkg-config,
  pacman,
  wayland,
}:

let
  version = "7.0.0";

  # The tests take the same list, since a plain `cargo test` builds every member.
  appCrates = [
    "--workspace"
    "--exclude"
    "toolbox-lint"
    "--exclude"
    "toolbox-xtask"
  ];

  testCrates = appCrates ++ [
    "--features"
    "toolbox-gui/testing"
  ];

  runtimeLibraries = callPackage ./runtime-libraries.nix { };

  common =
    {
      withClippy,
      withTests ? false,
    }:
    rustPlatform.buildRustPackage {
      pname = "garuda-toolbox";
      inherit version;

      src = ../.;

      cargoLock = {
        lockFile = ../Cargo.lock;
      };

      cargoBuildFlags = appCrates;
      cargoTestFlags = testCrates;

      doCheck = withTests;
      useNextest = true;
      cargoCheckType = "debug";
      env.NEXTEST_PROFILE = "ci";

      nativeBuildInputs = [
        makeWrapper
        pkg-config
      ]
      ++ lib.optionals withClippy [ clippy ];

      # The AUR review tests make their clones with git.
      nativeCheckInputs = [ gitMinimal ];

      buildInputs = [
        wayland
        pacman
      ];

      # The catalog path is compiled in, so the build names the output it installs to.
      preBuild = ''
        export GARUDA_TOOLBOX_PREFIX=$out
      '';

      postInstall = ''
        staged=$(mktemp -d)
        mv $out/bin/garuda-toolbox $staged/
        mv $out/bin/garuda-toolbox-helper $staged/
        rm -f $out/bin/*
        bash scripts/install.sh "" $out $staged
      '';

      # Only the app is wrapped. The helper, run via pkexec, must stay a plain binary.
      postFixup = ''
        wrapProgram $out/bin/garuda-toolbox \
          --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath runtimeLibraries} \
          --suffix XDG_DATA_DIRS : ${kdePackages.breeze-icons}/share
      '';

      meta = {
        description = "Maintain and configure Garuda Linux and other Arch based systems";
        mainProgram = "garuda-toolbox";
        homepage = "https://gitlab.com/garuda-linux/applications/toolbox";
        license = lib.licenses.gpl3Plus;
        platforms = lib.platforms.linux;
      };
    };
in
{
  package = common { withClippy = false; };

  lint = rustPlatform.buildRustPackage {
    pname = "toolbox-lint";
    inherit version;
    src = ../.;
    cargoLock.lockFile = ../Cargo.lock;
    cargoBuildFlags = [
      "-p"
      "toolbox-lint"
    ];
    cargoTestFlags = [
      "-p"
      "toolbox-lint"
    ];
    meta.mainProgram = "toolbox-lint";
  };

  check =
    let
      base = common { withClippy = true; };
    in
    base.overrideAttrs (_old: {
      name = "garuda-toolbox-check";

      buildPhase = ''
        runHook preBuild
        cargo clippy --offline --workspace --all-targets --features toolbox-gui/testing -- -D warnings
        runHook postBuild
      '';

      installPhase = ''
        mkdir -p $out
        touch $out/done
      '';

      postFixup = "";
    });

  # A failing run still builds, so CI can show its report. The `tests` check fails on the status.
  testReport =
    (common {
      withClippy = false;
      withTests = true;
    }).overrideAttrs
      (old: {
        name = "garuda-toolbox-test-report";

        # The build sandbox has no GPU.
        env = old.env // {
          TOOLBOX_TEST_VULKAN = callPackage ./test-vulkan.nix { };
          LD_LIBRARY_PATH = lib.makeLibraryPath runtimeLibraries;
        };

        buildPhase = ''
          runHook preBuild
          runHook postBuild
        '';

        # Not the nextest hook, which stops the build when a test fails. nextest skips doc tests.
        checkPhase = ''
          runHook preCheck
          status=0
          (set -o pipefail
            cargo nextest run --offline --show-progress=none -j "$NIX_BUILD_CORES" \
              ${lib.escapeShellArgs testCrates} 2>&1 | tee nextest.log) || status=$?
          (set -o pipefail
            cargo test --doc --offline -j "$NIX_BUILD_CORES" \
              ${lib.escapeShellArgs testCrates} 2>&1 | tee doctest.log) || status=$?
          sed 's/\x1b\[[0-9;]*m//g' nextest.log | sed -n '/^ *Summary \[/,$p' > failures.txt
          sed -n '/^failures:$/,/^test result: FAILED/p' doctest.log >> failures.txt
          runHook postCheck
        '';

        installPhase = ''
          mkdir -p $out
          echo "''${status:-1}" > $out/status
          if [ -e target/nextest/ci/junit.xml ]; then
            cp target/nextest/ci/junit.xml $out/
          fi
          if [ -e failures.txt ]; then
            cp failures.txt $out/
          fi
        '';

        postFixup = "";
      });
}
