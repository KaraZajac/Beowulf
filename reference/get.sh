#!/usr/bin/env bash
# Fetches the projects that Beowulf is built on or has learned from, each at the version it was written with. They aren't part of this repository.
# The tests need them: they run Baofeng's published bootloader and firmwares, and compare our firmware with Kestrel's.
set -euo pipefail
cd "$(dirname "$0")"

get() { # owner/name, version, folder
    [ -d "$3/.git" ] || git clone --quiet "https://github.com/$1.git" "$3"
    git -C "$3" checkout --quiet "$2"
    echo "$3 at ${2:0:12}"
}

get amoxu/Baofeng-UV-5RM-5RH-RE cc03870e0e29d9ded34a55d907d00167e8e0bb6f Baofeng-UV-5RM-5RH-RE
get polystirenman/UV-5RM-Kestrel 010f67d8e9cf9d303a075928826af268b0820631 UV-5RM-Kestrel
get jakegarrett13-afk/UV-5RM-Radio-Mod dff3703cc6b27501dc41e161f0eb140bf0a873e5 UV-5RM-Radio-Mod
get k5njm/uv-5rm-research 8c31e4c755d00470b13653955b20de287475ed47 uv-5rm-research
get KaraZajac/baofeng-5rhnrf-stock 731ed5545e5b55700dbb6b90a71dd84cb80c083c baofeng-5rhnrf-stock
