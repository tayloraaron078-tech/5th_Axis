#!/bin/bash
# One or two EMEET SmartCam C60E 4K Dual cameras on the Klipper host, as MJPEG streams for
# Fluidd and OBS: camera 1 at /webcam/ (port 8080), camera 2 at /webcam2/ (port 8081).
# Run on the host as the normal user (not with sudo): bash install.sh
# FIRST RUN: only camera 1 plugged in. Its serial number is stored, and any other C60E becomes
# camera 2, in any port and any order. Safe to run again.
# Undo: sudo systemctl disable --now printer-cam printer-cam2
#       sudo rm /etc/systemd/system/printer-cam{,2}.service /etc/udev/rules.d/99-printer-cam.rules
#       sudo gpasswd -d "$USER" video
set -euo pipefail
RES=${RES:-1920x1080}
FPS=${FPS:-30}
RULES=/etc/udev/rules.d/99-printer-cam.rules
[ "$(id -u)" -ne 0 ] || { echo "Run without sudo; it asks when needed."; exit 1; }

serial1=$(grep -oP 'ID_SERIAL_SHORT}=="\K[^"]+' "$RULES" 2>/dev/null | head -1 || true)
if [ -z "$serial1" ]; then
  cams=(/dev/v4l/by-id/usb-EMEET*C60E_4K_Dual*-video-index0)
  { [ ${#cams[@]} -eq 1 ] && [ -e "${cams[0]}" ]; } || {
    echo "Plug in only camera 1 for the first run (found: ${cams[*]})."; exit 1; }
  serial1=$(udevadm info -q property --property=ID_SERIAL_SHORT --value "${cams[0]}")
fi
[[ "$serial1" =~ ^[A-Za-z0-9_-]+$ ]] || { echo "Could not read camera 1's serial number."; exit 1; }

if ! command -v ustreamer >/dev/null || ! command -v v4l2-ctl >/dev/null; then
  sudo apt-get update
  sudo apt-get install -y --no-install-recommends ustreamer v4l-utils
fi

# index 0 = video, index 1 = metadata. Matched by name: the product ID differs between
# revisions (seen: 00e1 and 0137).
M='SUBSYSTEM=="video4linux", ATTRS{idVendor}=="328f", ATTRS{product}=="*C60E 4K Dual*", ATTR{index}=="0"'
sudo tee "$RULES" >/dev/null <<R
$M, ENV{ID_SERIAL_SHORT}=="$serial1", SYMLINK+="printer_cam"
$M, ENV{ID_SERIAL_SHORT}!="$serial1", SYMLINK+="printer_cam2"
R
sudo udevadm control --reload
sudo udevadm trigger --subsystem-match=video4linux
sudo udevadm settle

# Localhost only: nginx already serves 8080 as /webcam/ and 8081 as /webcam2/.
# The cameras' own JPEG frames are passed through, so there is no re-encoding.
# --persistent waits for a camera that is not plugged in.
service() {  # name device port
  sudo tee "/etc/systemd/system/$1.service" >/dev/null <<U
[Unit]
Description=Printer camera stream $2 (ustreamer)
After=network.target
StartLimitIntervalSec=0

[Service]
DynamicUser=yes
SupplementaryGroups=video
ExecStart=/usr/bin/ustreamer --device=$2 --format=MJPEG --encoder=HW --resolution=$RES --desired-fps=$FPS --persistent --host=127.0.0.1 --port=$3
Restart=always
RestartSec=5
Nice=10

[Install]
WantedBy=multi-user.target
U
}
service printer-cam /dev/printer_cam 8080
service printer-cam2 /dev/printer_cam2 8081

# Lets this user set camera controls (the zoom buttons).
sudo usermod -aG video "$USER"

sudo systemctl daemon-reload
sudo systemctl enable printer-cam printer-cam2
sudo systemctl restart printer-cam printer-cam2
sleep 5
ls -l /dev/printer_cam*
fail=0
for n in "" 2; do
  if ! [ -e "/dev/printer_cam$n" ]; then
    echo "Camera ${n:-1}: not plugged in"; [ -n "$n" ] || fail=1
  elif curl -fsS -m 10 -o /dev/null "http://localhost/webcam$n/?action=snapshot"; then
    echo "Camera ${n:-1}: OK at /webcam$n/"
  else
    echo "Camera ${n:-1}: FAILED. See: journalctl -u printer-cam$n"; fail=1
  fi
done
exit $fail
