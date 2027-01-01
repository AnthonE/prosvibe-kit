#!/usr/bin/env bash
# Copy in what the games own: the particles from Gates' crates/fx and the
# mixer from oneshot's crates/mix. Both are looked for beside this repo;
# or name them: ./sync.sh path/to/Gates path/to/oneshot
set -euo pipefail
cd "$(dirname "$0")"
gates=${1:-../Gates}
oneshot=${2:-../oneshot}
if [[ -d $gates ]]; then
  cp "$gates"/crates/fx/src/{atlas,pool,recipe,v3}.rs bevy_popfx/src/
else
  echo "no Gates at $gates: the particles are left as they are"
fi
if [[ -d $oneshot ]]; then
  cp "$oneshot/crates/mix/src/lib.rs" bevy_worklet_audio/src/mixer.rs
  ./build_mixer.sh
else
  echo "no oneshot at $oneshot: the mixer is left as it is"
fi
