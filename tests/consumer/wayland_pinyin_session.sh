set -euo pipefail
export XDG_RUNTIME_DIR="$(mktemp -d)" XDG_CURRENT_DESKTOP=sway XDG_SESSION_TYPE=wayland
export WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 WLR_RENDERER=pixman
unset DISPLAY WAYLAND_DISPLAY XMODIFIERS
out="$PWD/target/system-ime"
cat > "$XDG_RUNTIME_DIR/sway.conf" <<'CONFIG'
output * mode 1280x720
seat seat0 fallback true
default_border none
xwayland disable
CONFIG
sway -c "$XDG_RUNTIME_DIR/sway.conf" -d > "$out/sway.log" 2>&1 &
swaypid=$!
trap 'kill "$swaypid" 2>/dev/null || true' EXIT
for i in {1..100}; do
  if ls "$XDG_RUNTIME_DIR"/wayland-? >/dev/null 2>&1 && ls "$XDG_RUNTIME_DIR"/sway-ipc*.sock >/dev/null 2>&1; then break; fi
  if ! kill -0 "$swaypid"; then cat "$out/sway.log"; exit 1; fi
  sleep .1
done
export WAYLAND_DISPLAY="$(basename "$(ls "$XDG_RUNTIME_DIR"/wayland-? | head -1)")"
export SWAYSOCK="$(ls "$XDG_RUNTIME_DIR"/sway-ipc*.sock | head -1)"
wayland-info > "$out/globals.txt"
grep -E "zwp_text_input_manager_v3|zwp_input_method_manager_v2|zwp_virtual_keyboard_manager_v1" "$out/globals.txt"
for iface in zwp_text_input_manager_v3 zwp_input_method_manager_v2 zwp_virtual_keyboard_manager_v1; do grep -q "$iface" "$out/globals.txt"; done
wtype -s 180000 -P F24 -p F24 > "$out/seat-keyboard.log" 2>&1 &
sleep .3
swaymsg -t get_inputs > "$out/inputs.json"
fcitx5 --replace -D > "$out/fcitx.log" 2>&1 &
for i in {1..100}; do if fcitx5-remote 2>/dev/null | grep -qE '^[012]$'; then break; fi; sleep .1; done
python tests/consumer/wayland_pinyin.py "$YIO_KIT" "$GODOT_BIN" "$out"
