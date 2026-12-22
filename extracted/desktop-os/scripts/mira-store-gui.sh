#!/usr/bin/env bash
set -Eeuo pipefail
command -v zenity >/dev/null || { echo 'zenity is required for the graphical store'; exit 1; }
action="$(zenity --list --radiolist --title='MIRA Store' --text='Choose an app-management action.' \
  --width=560 --height=300 --column='Select' --column='Action' \
  TRUE 'Browse recommended apps' FALSE 'Browse all apps' FALSE 'Update an installed app' \
  FALSE 'Remove an installed app' FALSE 'Change device profile')" || exit 0

if [[ "$action" == 'Change device profile' ]]; then
  current="$(mira-store profile --machine)" || { zenity --error --text='Could not read the active profile.'; exit 1; }
  IFS=$'\t' read -r profile mode <<<"$current"
  current_mode=auto
  if [[ "$mode" == manual ]]; then current_mode="${profile,,}"; fi
  profile_choices=()
  for choice in auto lite balanced full; do
    selected=FALSE
    [[ "$choice" == "$current_mode" ]] && selected=TRUE
    profile_choices+=("$selected" "$choice")
  done
  selected_mode="$(zenity --list --radiolist --title='Device profile' \
    --text="Current profile: $profile ($mode). Automatic mode uses detected RAM." \
    --width=560 --height=320 --column='Select' --column='Mode' \
    "${profile_choices[@]}")" || exit 0
  [[ -n "$selected_mode" ]] || exit 0
  mira-store profile set "$selected_mode" || { zenity --error --text='Could not save the selected profile.'; exit 1; }
  zenity --info --title='MIRA Store' --text="Device profile set to $selected_mode."
  exit 0
fi

if [[ "$action" == 'Browse recommended apps' || "$action" == 'Browse all apps' ]] \
  && ! mira-store list --machine --limit 1 >/dev/null 2>&1; then
  zenity --question --title='Flathub catalogue' --text='Download the current Flathub application catalogue?' || exit 0
  mira-store sync || { zenity --error --text='Could not sync the Flathub catalogue.'; exit 1; }
fi

categories="$(mira-store categories --source all)" || { zenity --error --text='Could not load application categories.'; exit 1; }
category="$(printf 'All categories\n%s\n' "$categories" | zenity --list --title='MIRA Store' \
  --text='Filter applications by category.' --width=520 --height=520 --column='Category')" || exit 0
[[ -n "$category" ]] || exit 0

profile_state="$(mira-store profile --machine)" || { zenity --error --text='Could not read the active profile.'; exit 1; }
IFS=$'\t' read -r profile mode <<<"$profile_state"

if [[ "$action" == 'Browse recommended apps' || "$action" == 'Browse all apps' ]]; then
  profile_filter=()
  [[ "$action" == 'Browse recommended apps' ]] && profile_filter+=(--recommended-only)
  rows="$(mira-store catalog --source all --category "$category" "${profile_filter[@]}" --machine)"
  title='Browse applications'
else
  rows="$(mira-store installed --machine | awk -F '\t' -v wanted="$category" '$5 == "yes" && (wanted == "All categories" || $4 == wanted)')"
  title="$action"
fi
title="$title | Profile: $profile ($mode)"
[[ -n "$rows" ]] || { zenity --info --text='No matching applications are available for this action.'; exit 0; }

selected="$(printf '%s\n' "$rows" | zenity --list --title='MIRA Store' --text="$title" \
  --width=1150 --height=720 --column='Source' --column='Application ID' --column='Name' \
  --column='Category' --column='Installed' --column='Recommended' --column='Summary' --search-column=3 \
  --print-column=ALL --separator=$'\t')" || exit 0
[[ -n "$selected" ]] || exit 0
IFS=$'\t' read -r source app_id name app_category installed recommended summary <<<"$selected"
details="$(mira-store info --source "$source" "$app_id")" || {
  zenity --error --text='Could not load application details.'
  exit 1
}
if ! zenity --question --title="$name" --width=620 --text="$details"; then
  exit 0
fi

case "$action" in
  'Browse recommended apps'|'Browse all apps') operation=install ;;
  'Update an installed app') operation=update ;;
  'Remove an installed app') operation=remove ;;
  *) exit 2 ;;
esac
xterm -hold -T "MIRA Store: $operation $name" -e mira-store "$operation" --source "$source" "$app_id"
