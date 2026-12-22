#!/usr/bin/env bash
set -Eeuo pipefail
MARKER="${HOME}/.config/miraos/first-run-complete"
[[ -e "$MARKER" ]] && exit 0
mkdir -p "$(dirname "$MARKER")"
choice="no"
if command -v zenity >/dev/null 2>&1; then
  if zenity --question --title='Welcome to MIRAOS' --text='Would you like to configure the optional local MIRA AI assistant? Ollama must be installed separately by an administrator; the model download will require your approval and uses extra disk space and memory.' --ok-label='Install AI' --cancel-label='Not now'; then choice=yes; fi
else
  printf 'Install optional local AI assistant? This downloads a model and uses extra disk/RAM. [y/N] '
  read -r answer || true
  [[ "${answer:-}" =~ ^[Yy]$ ]] && choice=yes
fi
if [[ "$choice" == yes ]]; then
  if command -v ollama >/dev/null 2>&1; then
    if command -v zenity >/dev/null 2>&1; then
      if zenity --question --title='MIRA AI model' --text='Download the lightweight Qwen 2.5 0.5B model (several hundred MB)?'; then xterm -T 'MIRA AI setup' -e mira-ai setup qwen2.5:0.5b; fi
    else
      mira-ai setup qwen2.5:0.5b || true
    fi
  else
    if command -v zenity >/dev/null 2>&1; then
      zenity --info --title='MIRA AI' --text='Ollama is not included in MIRAOS and is not installed. Ask an administrator to install the runtime, then run mira-ai setup. No model was downloaded.' || true
    else
      echo 'Ollama is not included. Ask an administrator to install it, then run mira-ai setup. No model was downloaded.'
    fi
  fi
fi
# Flathub is opt-in via first-run prompt; no apps are installed automatically.
if command -v flatpak >/dev/null 2>&1 && command -v zenity >/dev/null 2>&1; then
  if zenity --question --title='MIRA Store' --text='Enable Flathub so MIRA Store can browse thousands of real applications?'; then
    flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo || true
    mira-store sync || true
  fi
fi
touch "$MARKER"
