#!/usr/bin/env bash
set -euo pipefail
dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
root="${CARGO_HOME:-$HOME/.cargo}"
if [ -f "$dir/Cargo.toml" ]; then
    cargo install --path "$dir" --locked --force --root "$root"
else
    # A release archive holds the finished program instead of the source.
    mkdir -p "$root/bin"
    install -m755 "$dir/ricecalc" "$root/bin/.ricecalc.new"
    mv -f "$root/bin/.ricecalc.new" "$root/bin/ricecalc"
fi
data="${XDG_DATA_HOME:-$HOME/.local/share}"
icons="$data/icons/hicolor"
mkdir -p "$data/applications" "$icons/scalable/apps"
sed "s|^Exec=ricecalc|Exec=$root/bin/ricecalc|" "$dir/packaging/ricecalc.desktop" > "$data/applications/ricecalc.desktop"
install -m644 "$dir/assets/icons/ricecalc.svg" "$icons/scalable/apps/ricecalc.svg"
for size in 16 24 32 48 64 128 256; do
    mkdir -p "$icons/${size}x${size}/apps"
    install -m644 "$dir/assets/icons/ricecalc-$size.png" "$icons/${size}x${size}/apps/ricecalc.png"
done
command -v update-desktop-database >/dev/null && update-desktop-database "$data/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$icons" || true
echo "Installed RiceCalc to $root/bin/ricecalc"
