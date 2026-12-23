#!/usr/bin/env bash
# Install the tilt (B) panel on the Klipper host. Run as your normal user
# (it uses sudo only for nginx). Safe to run again.
#
#   ./install.sh              link tilt_panel.cfg + add /tilt/ to Fluidd's nginx site
#   ./install.sh --no-nginx   only link tilt_panel.cfg
#
# It does NOT edit printer.cfg or moonraker.conf: it prints the lines to add.
# Overrides (mainly for testing): CONFIG_DIR, NGINX_SITE, NGINX_SNIPPET, SUDO,
# NGINX_TEST, NGINX_RELOAD, NGINX_USER.
set -euo pipefail

PANEL_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CONFIG_DIR="${CONFIG_DIR:-$HOME/printer_data/config}"
NGINX_SITE="${NGINX_SITE:-/etc/nginx/sites-available/fluidd}"
NGINX_SNIPPET="${NGINX_SNIPPET:-/etc/nginx/snippets/tilt_panel.conf}"
SUDO="${SUDO-sudo}"
NGINX_TEST="${NGINX_TEST:-$SUDO nginx -t}"
NGINX_RELOAD="${NGINX_RELOAD:-$SUDO systemctl reload nginx}"
NGINX_USER="${NGINX_USER:-www-data}"
INCLUDE_LINE="    include ${NGINX_SNIPPET};  # tilt_panel"
DO_NGINX=1

for arg in "$@"; do
  case "$arg" in
    --no-nginx) DO_NGINX=0 ;;
    -h|--help) sed -n '2,11p' "$0"; exit 0 ;;
    *) echo "Unknown option: $arg" >&2; exit 2 ;;
  esac
done

say()  { printf '\033[1;32m==>\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mWARN:\033[0m %s\n' "$*" >&2; }
die()  { printf '\033[1;31mERROR:\033[0m %s\n' "$*" >&2; exit 1; }

for f in klipper/tilt_panel.cfg web/index.html web/view.html web/tilt_logic.js web/tilt_panel.js \
         web/tilt_panel.css nginx/tilt_panel.conf.in; do
  [ -f "$PANEL_DIR/$f" ] || die "missing $PANEL_DIR/$f"
done
[ -d "$CONFIG_DIR" ] || die "Klipper config folder not found: $CONFIG_DIR (set CONFIG_DIR=...)"

# ------------------------------------------------------------ 1. Klipper macros
link="$CONFIG_DIR/tilt_panel.cfg"
target="$PANEL_DIR/klipper/tilt_panel.cfg"
if [ -L "$link" ]; then
  if [ "$(readlink "$link")" = "$target" ]; then
    say "tilt_panel.cfg already linked"
  else
    die "$link is a link to $(readlink "$link"), not this copy. Remove it first (./uninstall.sh from that copy)."
  fi
elif [ -e "$link" ]; then
  die "$link exists and is a regular file. Not overwriting it: rename it, then run again."
else
  ln -s "$target" "$link"
  say "linked $link -> $target"
fi

# ------------------------------------------------------------ 2. nginx /tilt/
nginx_done=0
if [ "$DO_NGINX" = 1 ]; then
  if [ ! -f "$NGINX_SITE" ]; then
    warn "nginx site $NGINX_SITE not found (Fluidd not installed by KIAUH?). Skipping nginx."
    warn "Add the block from nginx/tilt_panel.conf.in to your Fluidd server block by hand."
  else
    tmp_snip="$(mktemp)"
    tmp_site="$(mktemp)"
    trap 'rm -f "$tmp_snip" "$tmp_site"' EXIT
    sed "s#@PANEL_WEB_DIR@#$PANEL_DIR/web#" "$PANEL_DIR/nginx/tilt_panel.conf.in" > "$tmp_snip"
    $SUDO mkdir -p "$(dirname "$NGINX_SNIPPET")"
    snip_backup=""
    if [ -f "$NGINX_SNIPPET" ]; then
      snip_backup="$NGINX_SNIPPET.bak"
      $SUDO cp -p "$NGINX_SNIPPET" "$snip_backup"
    fi
    $SUDO install -m 644 "$tmp_snip" "$NGINX_SNIPPET"
    say "wrote $NGINX_SNIPPET"

    backup=""
    if grep -qF "include ${NGINX_SNIPPET};" "$NGINX_SITE"; then
      say "Fluidd nginx site already includes the panel"
    else
      # Insert the include before the first "location / {" (inside Fluidd's server block).
      awk -v inc="$INCLUDE_LINE" '
        !done && $0 ~ /^[ \t]*location[ \t]+\/[ \t]*\{/ { print inc; print ""; done=1 }
        { print }
        END { if (!done) exit 3 }
      ' "$NGINX_SITE" > "$tmp_site" || {
        $SUDO rm -f "$NGINX_SNIPPET"
        die "no 'location / {' line in $NGINX_SITE: add 'include $NGINX_SNIPPET;' to the Fluidd server block by hand."
      }
      backup="$NGINX_SITE.tilt_panel.bak"
      $SUDO cp -p "$NGINX_SITE" "$backup"
      $SUDO cp "$tmp_site" "$NGINX_SITE"
      say "added the include to $NGINX_SITE (backup: $backup)"
    fi

    if $NGINX_TEST; then
      $NGINX_RELOAD
      say "nginx reloaded: panel at http://<printer>/tilt/, big view at http://<printer>/tilt/view.html"
      nginx_done=1
    else
      warn "nginx -t failed: putting everything back"
      if [ -n "$backup" ]; then $SUDO cp -p "$backup" "$NGINX_SITE"; fi
      if [ -n "$snip_backup" ]; then $SUDO cp -p "$snip_backup" "$NGINX_SNIPPET"
      else $SUDO rm -f "$NGINX_SNIPPET"; fi
      $NGINX_TEST || true
      die "nginx config test failed; nginx was NOT reloaded and is unchanged."
    fi

    # nginx must be able to read the web folder (KIAUH already makes $HOME
    # traversable for Fluidd, so this normally passes).
    if [ -n "$SUDO" ] && id "$NGINX_USER" >/dev/null 2>&1; then
      if ! $SUDO -u "$NGINX_USER" test -r "$PANEL_DIR/web/index.html"; then
        warn "nginx user '$NGINX_USER' can't read $PANEL_DIR/web (you'd get 403/404)."
        warn "Fix: chmod o+x on each parent folder, e.g.  chmod o+x \"$HOME\""
      fi
    fi
  fi
fi

# ------------------------------------------------------------ 3. what to add by hand
repo_root="$(git -C "$PANEL_DIR" rev-parse --show-toplevel 2>/dev/null || true)"
cat <<EOF

------------------------------------------------------------------------
Done. Now add these by hand (Fluidd: Configuration tab):

1) printer.cfg, after the [manual_stepper tilt] / HOME_TILT section:

   [include tilt_panel.cfg]

   then FIRMWARE_RESTART (or RESTART). Check in the console:  TILT_STATUS

2) moonraker.conf, to show the panel as a Fluidd camera card:

   [webcam tilt_panel]
   service: iframe
   stream_url: /tilt/
   aspect_ratio: 4:3
   icon: mdiAngleAcute

   then restart Moonraker. In Fluidd's dashboard, the Camera card now has
   a "tilt_panel" entry. Or open http://<printer>/tilt/ directly.
EOF
if [ -n "$repo_root" ]; then
  origin="$(git -C "$repo_root" remote get-url origin 2>/dev/null || echo '<origin url>')"
  branch="$(git -C "$repo_root" rev-parse --abbrev-ref HEAD 2>/dev/null || echo main)"
  cat <<EOF

3) Optional, moonraker.conf, to get updates in Fluidd's Software Updates:

   [update_manager tilt_panel]
   type: git_repo
   path: $repo_root
   origin: $origin
   primary_branch: $branch
   is_system_service: False
   managed_services: klipper

   (Moonraker refuses updates while printing; managed_services restarts
   Klipper after an update so changed macros load.)
EOF
fi
if [ "$nginx_done" = 0 ] && [ "$DO_NGINX" = 1 ]; then
  echo; warn "nginx was not set up, so /tilt/ is not served yet (see the warnings above)."
fi
echo "------------------------------------------------------------------------"
