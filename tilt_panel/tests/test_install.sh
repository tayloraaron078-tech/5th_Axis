#!/usr/bin/env bash
# Sandbox test for install.sh / uninstall.sh: no sudo, no real nginx, nothing
# outside a temp folder. Uses a copy of KIAUH's Fluidd nginx site.
#   bash tests/test_install.sh
set -uo pipefail
PANEL_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
fails=0
ok()   { printf 'ok   %s\n' "$*"; }
bad()  { printf 'FAIL %s\n' "$*"; fails=$((fails+1)); }
check() { if eval "$2"; then ok "$1"; else bad "$1"; fi; }

mkdir -p "$T/config" "$T/nginx/sites-available" "$T/nginx/snippets"
SITE="$T/nginx/sites-available/fluidd"
cat > "$SITE" <<'EOF'
server {
    listen 80;
    access_log /var/log/nginx/fluidd-access.log;
    error_log /var/log/nginx/fluidd-error.log;
    root /home/pi/fluidd;
    index index.html;
    server_name _;
    client_max_body_size 0;
    proxy_request_buffering off;

    location / {
        try_files $uri $uri/ /index.html;
    }

    location = /index.html {
        add_header Cache-Control "no-store, no-cache, must-revalidate";
    }

    location /websocket {
        proxy_pass http://apiserver/websocket;
    }
}
EOF
cp "$SITE" "$T/site.orig"
printf '[printer]\nkinematics: cartesian\n' > "$T/config/printer.cfg"

export CONFIG_DIR="$T/config" NGINX_SITE="$SITE" NGINX_SNIPPET="$T/nginx/snippets/tilt_panel.conf"
export SUDO="" NGINX_RELOAD="true"

# --- install
NGINX_TEST="true" bash "$PANEL_DIR/install.sh" > "$T/out1" 2>&1
check "install exits 0" "[ $? -eq 0 ]"
if [ -L "$CONFIG_DIR/tilt_panel.cfg" ]; then
  check "cfg symlink points at the repo copy" "[ \"\$(readlink \"$CONFIG_DIR/tilt_panel.cfg\")\" = \"$PANEL_DIR/klipper/tilt_panel.cfg\" ]"
else
  echo "skip symlink check (this shell made a copy, not a symlink: Windows Git Bash)"
fi
check "snippet written with the web path" "grep -qF 'alias $PANEL_DIR/web/;' '$NGINX_SNIPPET'"
check "include inserted once" "[ \$(grep -c 'tilt_panel.conf;' '$SITE') -eq 1 ]"
check "include sits before 'location / {'" \
  "[ \$(grep -n 'tilt_panel.conf;' '$SITE' | cut -d: -f1) -lt \$(grep -n 'location / {' '$SITE' | cut -d: -f1) ]"
check "site backup made" "cmp -s '$T/site.orig' '$SITE.tilt_panel.bak'"
check "prints the printer.cfg include" "grep -qF '[include tilt_panel.cfg]' '$T/out1'"
check "prints the webcam section" "grep -qF 'service: iframe' '$T/out1'"

# --- install again: idempotent
if [ ! -L "$CONFIG_DIR/tilt_panel.cfg" ]; then
  rm -f "$CONFIG_DIR/tilt_panel.cfg"   # no symlinks here: the copy would (rightly) be refused
  echo "note: no symlink support, idempotency only checked for nginx"
fi
NGINX_TEST="true" bash "$PANEL_DIR/install.sh" > "$T/out2" 2>&1
check "second install exits 0 (idempotent)" "[ $? -eq 0 ]"
check "still one include" "[ \$(grep -c 'tilt_panel.conf;' '$SITE') -eq 1 ]"

# --- refuses to clobber a real file
rm -f "$CONFIG_DIR/tilt_panel.cfg"; echo "# mine" > "$CONFIG_DIR/tilt_panel.cfg"
NGINX_TEST="true" bash "$PANEL_DIR/install.sh" > "$T/out3" 2>&1
check "refuses to overwrite a regular tilt_panel.cfg" "[ $? -ne 0 ] && grep -q '# mine' '$CONFIG_DIR/tilt_panel.cfg'"
rm -f "$CONFIG_DIR/tilt_panel.cfg"

# --- uninstall refuses while printer.cfg includes it
echo "[include tilt_panel.cfg]" >> "$CONFIG_DIR/printer.cfg"
NGINX_TEST="true" bash "$PANEL_DIR/uninstall.sh" > "$T/out4" 2>&1
check "uninstall refuses while printer.cfg includes it" "[ $? -ne 0 ] && grep -q 'tilt_panel.conf;' '$SITE'"
sed -i '/tilt_panel.cfg/d' "$CONFIG_DIR/printer.cfg"

# --- uninstall
NGINX_TEST="true" bash "$PANEL_DIR/uninstall.sh" > "$T/out5" 2>&1
check "uninstall exits 0" "[ $? -eq 0 ]"
check "site back to the original" "cmp -s '$T/site.orig' '$SITE'"
check "snippet removed" "[ ! -e '$NGINX_SNIPPET' ]"

# --- failed nginx -t on install rolls back
NGINX_TEST="false" bash "$PANEL_DIR/install.sh" > "$T/out6" 2>&1
check "install with failing nginx -t exits non-zero" "[ $? -ne 0 ]"
check "site unchanged after failed nginx -t" "cmp -s '$T/site.orig' '$SITE'"
check "no snippet left after failed nginx -t" "[ ! -e '$NGINX_SNIPPET' ]"

# --- site with no 'location / {' -> refuses, no change
grep -v 'location / {' "$T/site.orig" > "$SITE"; cp "$SITE" "$T/site.noloc"
NGINX_TEST="true" bash "$PANEL_DIR/install.sh" > "$T/out7" 2>&1
check "unknown site layout: refuses" "[ $? -ne 0 ] && cmp -s '$T/site.noloc' '$SITE'"

# --- --no-nginx leaves nginx alone
cp "$T/site.orig" "$SITE"; rm -f "$CONFIG_DIR/tilt_panel.cfg"
NGINX_TEST="false" bash "$PANEL_DIR/install.sh" --no-nginx > "$T/out8" 2>&1
check "--no-nginx exits 0 and leaves the site alone" "[ $? -eq 0 ] && cmp -s '$T/site.orig' '$SITE'"

echo
[ "$fails" -eq 0 ] && echo "ALL PASSED" || { echo "$fails FAILED"; exit 1; }
