#!/usr/bin/env bash
# Remove what install.sh added. Run as your normal user (sudo for nginx).
# First take "[include tilt_panel.cfg]" (and tilt_display_fallback.cfg, if used)
# out of printer.cfg, and [webcam tilt_panel] / [update_manager tilt_panel] out of
# moonraker.conf: Klipper won't start with an include whose file is gone.
# Same overrides as install.sh.
set -euo pipefail

PANEL_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CONFIG_DIR="${CONFIG_DIR:-$HOME/printer_data/config}"
NGINX_SITE="${NGINX_SITE:-/etc/nginx/sites-available/fluidd}"
NGINX_SNIPPET="${NGINX_SNIPPET:-/etc/nginx/snippets/tilt_panel.conf}"
SUDO="${SUDO-sudo}"
NGINX_TEST="${NGINX_TEST:-$SUDO nginx -t}"
NGINX_RELOAD="${NGINX_RELOAD:-$SUDO systemctl reload nginx}"

say()  { printf '\033[1;32m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mWARN:\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[1;31mERROR:\033[0m %s\n' "$*" >&2; exit 1; }

# Refuse while printer.cfg still includes it (Klipper would fail to start).
for cfg in "$CONFIG_DIR"/printer.cfg; do
  if [ -f "$cfg" ] && grep -Eq '^[[:space:]]*\[include[[:space:]]+tilt_(panel|display_fallback)\.cfg\]' "$cfg"; then
    die "printer.cfg still has [include tilt_panel.cfg]: remove it (and RESTART) first."
  fi
done

for name in tilt_panel.cfg tilt_display_fallback.cfg; do
  link="$CONFIG_DIR/$name"
  if [ -L "$link" ]; then
    case "$(readlink "$link")" in
      "$PANEL_DIR"/*) rm "$link"; say "removed link $link" ;;
      *) warn "$link links elsewhere ($(readlink "$link")): left alone" ;;
    esac
  elif [ -e "$link" ]; then
    warn "$link is a regular file, not our link: left alone"
  fi
done

if [ -f "$NGINX_SITE" ] && grep -qF "include ${NGINX_SNIPPET};" "$NGINX_SITE"; then
  tmp="$(mktemp)"
  trap 'rm -f "$tmp"' EXIT
  # drop our include line and the blank line install.sh added after it
  awk -v inc="include ${NGINX_SNIPPET};" '
    skip_blank && /^[ \t]*$/ { skip_blank=0; next }
    { skip_blank=0 }
    index($0, inc) { skip_blank=1; next }
    { print }
  ' "$NGINX_SITE" > "$tmp"
  backup="$NGINX_SITE.tilt_panel_uninstall.bak"
  $SUDO cp -p "$NGINX_SITE" "$backup"
  $SUDO cp "$tmp" "$NGINX_SITE"
  if $NGINX_TEST; then
    $SUDO rm -f "$NGINX_SNIPPET"
    $NGINX_RELOAD
    say "removed /tilt/ from $NGINX_SITE and reloaded nginx (backup: $backup)"
  else
    $SUDO cp -p "$backup" "$NGINX_SITE"
    die "nginx -t failed after the edit; the site file was put back. Nothing reloaded."
  fi
else
  $SUDO rm -f "$NGINX_SNIPPET"
  say "nginx: nothing to remove"
fi

say "Uninstalled. The panel files in $PANEL_DIR were not touched."
