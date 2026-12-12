#!/bin/bash
# toolchain.sh: the C compiler a build on this PC uses, zig 0.13.0, downloaded
# into the kit's toolchain folder once and checked; prints its path. The kit's
# window runs this before it builds games itself (kit/src/jobs.rs).
set -euo pipefail
repo="$(cd "$(dirname "$0")/.." && pwd)"
case "$(uname -m)" in
    x86_64) arch=x86_64 zig_sum=d45312e61ebcc48032b77bc4cf7fd6915c11fa16e4aad116b66c9468211230ea ;;
    aarch64) arch=aarch64 zig_sum=041ac42323837eb5624068acd8b00cd5777dac4cf91179e8dad7a7e90dd0c556 ;;
    *) echo "no compiler for $(uname -m)"; exit 1 ;;
esac
zig_name="zig-linux-$arch-0.13.0"
zig="$repo/toolchain/$zig_name/zig"
if [ ! -x "$zig" ]; then
    echo "== downloading the C compiler, zig 0.13.0, once"
    archive="$repo/toolchain/$zig_name.tar.xz"
    mkdir -p "$repo/toolchain"
    curl -fSL "https://ziglang.org/download/0.13.0/$zig_name.tar.xz" -o "$archive" && echo "$zig_sum  $archive" | sha256sum -c --quiet - ||
        { rm -f "$archive"; echo "the download isn't the compiler it should be"; exit 1; }
    rm -rf "$repo/toolchain/.part" && mkdir "$repo/toolchain/.part" && tar -xJf "$archive" -C "$repo/toolchain/.part" &&
        mv "$repo/toolchain/.part/$zig_name" "$repo/toolchain/"
    rm -rf "$archive" "$repo/toolchain/.part"
fi
echo "zig=$zig"
