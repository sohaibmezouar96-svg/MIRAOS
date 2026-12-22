# MIRAOS 0.4.2 build status

## Implemented in source
- Added the custom **Mirape** desktop shell: desktop surface, app shortcuts, bottom panel, app search/launcher, status and settings window.
- Removed XFCE packages, XFCE LightDM session selection, XFCE user defaults and XFCE terminal launch references.
- Added a dedicated LightDM session named `mirape` and a custom Openbox theme/configuration. Openbox is only the X11 window manager backend; Mirape draws the desktop UI.
- Added dynamic discovery of installed XDG `.desktop` launchers, including per-user and system Flatpak exports, in the searchable app launcher.
- Added English, French and Arabic catalogs, saved language selection, Arabic text shaping/RTL layout, localized XDG launcher names and French/Arabic/US keyboard layouts.
- Added keyboard shortcuts: Super+Space launcher, Super+E file manager, Super+Enter terminal, Alt+Tab window switching and Alt+F4 close.
- Kept the Rust app store/browser/AI utilities, Flatpak store integration, Distrobox compatibility helper and first-run prompts. Store catalogue sync is now distinct from Flatpak upgrades; the GUI exposes install, update and remove actions.
- Expanded MIRA Store with categorized Flathub/APT catalogs, installed state, profile-based recommendations, details, and PolicyKit-backed APT operations.
- Added `mira-profile` detection for RAM, cgroup-aware CPU capacity, free root-disk space, dpkg architecture, 32-bit CPU capability and i386 multiarch state. Profiles are Lite (<4 GiB), Balanced (4-8 GiB), and Full (>8 GiB), with per-user overrides.
- Added Lite/Balanced/Full optional package profiles. Balanced and Full include Wine/Winetricks; a chroot hook enables i386 Wine libraries, and `.exe` files launch through a per-user prefix with confirmation.
- Added a unified categorized store catalog for Flathub and curated Debian APT apps, profile recommendations, installed status, details, and source-specific install/update/remove operations.
- Added a mockable `mira-profile` hardware detector and user override; profiles derive from RAM while store recommendations also consider available CPU cores and disk space.
- Split optional ISO packages into Lite, Balanced and Full profile files. Balanced/Full add Wine, Winetricks and fonts; the chroot hook enables i386 Wine libraries. `.exe` files open through a confirmation wrapper and per-user prefix.
- Pinned Debian and security archive snapshots and live-build version `1:20250814` in repository configuration.
- Updated ISO packaging to install Mirape sources, session launcher, theme and configuration.
- No QEMU build or test step.

## Boot-path review and fixes in 0.4.2 source
- Configured Debian trixie live-build with explicit Debian/security snapshot mirrors, `--mode debian`, and `--ignore-system-defaults`; the ISO path checks the BIOS/UEFI catalog after creation.
- Explicitly included `user-setup`; live-config now creates the `mira` live account during boot rather than pre-creating it in the immutable chroot.
- Added the live-config default group configuration and fixed subordinate UID/GID ranges for rootless Podman/Distrobox.
- Added startup preflight and per-user session logging for Mirape/Openbox.
- Added an explicit systemd ordering drop-in so LightDM starts only after live-config has created the live user.
- Added the live-config `noroot` option after discovering its default sudo and PolicyKit privilege grants for live users; the MIRAOS live account no longer receives automatic administrator access. The AI first-run text now explains that installing Ollama needs separate administrator setup.
- Fixed a Mirape desktop hit-area tagging bug and added a regression assertion; the launcher now shows an empty-search message.
- Added persistent Mirape accent-color settings and safer error handling for external settings tools.
- Added explicit Debian packages for console keyboard layouts, PulseAudio-compatible PipeWire output and `xdg-open` integration.
- Added `scripts/check-boot.sh` and strengthened ISO verification to require BIOS and UEFI El Torito entries.

## Static checks completed
- Python syntax compilation and AST parse passed for `mirape/mirape-shell.py`.
- Shell syntax checks passed for build, session and helper scripts.
- Boot preflight is now run automatically before the ISO build stage.
- Openbox XML and LightDM session desktop entry parsed successfully.
- Confirmed the live package list contains no XFCE packages and LightDM selects `mirape`.
- Ran a Tk/Xvfb smoke test covering shell startup, app launcher, installed desktop-app discovery/launch, settings and power menu.
- Added launcher fixtures covering English/French/Arabic XDG names, saved locale selection, and locale propagation to child applications.
- `cargo check --workspace`, `cargo test --workspace` (11 tests), and `cargo build --release --workspace` passed in the current workspace.
- `scripts/build-all.sh` passed, including Rust, Mirape, boot-source, shell syntax, and framebuffer demo checks.
- Four hardware profile tests passed with simulated RAM values across all classes, mock CPU/disk/architecture values, and a manual override.
- Store tests passed for the curated APT catalog and recommendations constrained by profile, CPU and free disk space.
- Profile package consistency checks passed; the Wine launcher help/syntax and Wine MIME/session checks passed.
- Debian trixie live-build `1:20250814` accepted the pinned configuration and `lb config --validate` passed in an isolated temporary directory.

## Not yet verified
- ISO creation and post-build verification have not been run. The current Ubuntu 24.04 host has live-build `3.0~a57`, which is intentionally rejected; the pinned Debian trixie live-build `1:20250814` config was extracted and validated in a temporary directory.
- Real Xorg + LightDM + Mirape session startup.
- Openbox integration was skipped in the local UI smoke test because Openbox is not installed on the host. Keyboard/mouse behavior, hardware launchers, network indicator and settings tools still need a full session/physical-device test.
- The Wine multiarch hook, APT authorization dialog, and real Windows applications have not been exercised in a built ISO; compatibility varies by application.
- Actual memory/CPU use and graphical performance.

## Technical boundaries
MIRAOS uses Debian's Linux kernel, systemd, Xorg, Openbox, Firefox ESR, Flatpak and Distrobox. Mirape is the custom desktop shell, but is not a new kernel or a standalone Wayland compositor. MIRA Browser uses Firefox ESR as its web engine. Flatpak is the preferred sandbox for untrusted GUI applications; Distrobox is a compatibility environment, not an equivalent security boundary. Ollama is not bundled.


## Cloud build preparation
- Added a Debian 13 GitHub Codespaces devcontainer requesting 4 CPU, 16 GB RAM and 64 GB storage.
- Added an idempotent dependency installer for Rust 1.85+, pinned Debian live-build, Debian Live build tools, Python/Tk and Xvfb.
- Added a preflight that checks amd64, required commands, 28 GiB free space and actual temporary-mount capability before an expensive ISO build.
- Added a single cloud build entry point that runs Rust/Mirape/boot tests, requires Openbox/Xvfb integration, builds the ISO and verifies BIOS/UEFI El Torito metadata.
- Added mocked profile threshold/override tests to `scripts/build-all.sh` and profile/Wine package assertions to `scripts/check-boot.sh`.
- Documented quota, private-repository, cost and container-capability limitations in docs/CLOUD_CODESPACES_AR.md.
- No cloud machine has been created, no repository has been published, no paid service has been activated, and no ISO has been built in the cloud. These require the user's GitHub connection/account action and the Codespaces capability check.
