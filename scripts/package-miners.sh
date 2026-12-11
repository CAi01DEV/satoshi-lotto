#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

OUT="satoshi-lotto-ui/src-tauri/miners"

test -x cpuminer-opt/cpuminer
test -x bfgminer/bfgminer
command -v patchelf >/dev/null

mkdir -p "$OUT/bfgminer/lib" "$OUT/bfgminer/kernels"

install -m 755 cpuminer-opt/cpuminer "$OUT/cpuminer"
install -m 755 bfgminer/bfgminer "$OUT/bfgminer/bfgminer"

cp -L bfgminer/libbase58/.libs/libbase58.so.0 \
"$OUT/bfgminer/lib/"

cp -L bfgminer/libblkmaker/.libs/libblkmaker-0.1.so.8 \
"$OUT/bfgminer/lib/"

cp -L bfgminer/libblkmaker/.libs/libblkmaker_jansson-0.1.so.8 \
"$OUT/bfgminer/lib/"

patchelf --set-rpath '$ORIGIN/lib' "$OUT/bfgminer/bfgminer"

for LIB in "$OUT"/bfgminer/lib/*.so.*; do
    patchelf --set-rpath '$ORIGIN' "$LIB"
done

while IFS= read -r -d '' KERNEL; do
    DEST="$OUT/bfgminer/kernels/$(basename "$KERNEL")"
    if [ -f "$DEST" ]; then
        cmp "$KERNEL" "$DEST"
    else
        cp "$KERNEL" "$DEST"
    fi
done < <(find bfgminer -type f -name '*.cl' -print0)

test -f "$OUT/bfgminer/kernels/poclbm.cl"

echo "Mining resources prepared."
