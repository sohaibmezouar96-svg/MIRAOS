MIRAOS 0.4.2
==========
A Debian 13 based Linux desktop with the custom Mirape desktop shell.
Mirape provides the desktop surface, app launcher/search, bottom panel and settings.
Openbox is only the X11 window-manager backend for normal application windows;
XFCE is not installed. Linux kernel, systemd, udev and Xorg come from Debian.
MIRA Store indexes real Flathub metadata and installs apps through Flatpak.
MIRA Browser uses Firefox ESR as its web engine. MIRA AI is optional and uses
Ollama; no model is preinstalled or downloaded without user approval.

Commands:
  Super+Space        Open Mirape app launcher
  Super+E            Open Files
  Super+Enter        Open Terminal
  mira-store sync | list | search WORDS | info APP_ID | install APP_ID | remove APP_ID
  mira-browser [URL]
  mira-ai setup [MODEL] | chat [MODEL]
  mira-compat create <debian|fedora|arch> <app-id>
  mira-compat enter <app-id>

Flatpak applications receive per-app sandbox permissions and per-app data.
Foreign Debian/RPM/Arch applications should be used in separate Distrobox containers
when possible. Distrobox is not an equivalent security boundary to Flatpak.
Not every binary from every distribution can run: CPU architecture, kernel APIs,
graphics, libraries and license restrictions still apply.
