# Gesture Lab

Open the generated HTML in a WebGL browser. It works offline. Drag the mannequin to orbit, scroll to zoom, press Space to play or pause and use the arrow keys to step between samples. Scrub directly on the speed graph. The amber line tracks the palm, and the teal band marks the contact interval.

## Build and test

Use the same Rust environment and dependency cache as the Windows payload build. From the repository root, run

    cargo test --offline --manifest-path mods/intimacy/Cargo.toml --lib spank
    pwsh -File tools/gesture-lab/build.ps1 -OutputPath "$HOME\Desktop\Gesture Lab.html"

The script installs Three.js 0.160.1 in a temporary cache on first use. To build offline, pass -ThreeDir with the path to an installed three package containing build/three.min.js and LICENSE. The default output is beside the script.

The Rust exporter samples the production torso, clavicle, arm and wrist solve every 5 ms. The browser interpolates between solved poses. Rebuild after changing the Rust animation. The four built-in scenarios use reconstructed geometry and exercise different target heights, lateral motion and reach. Tests check segment lengths, joint continuity, palm contact, wrist bend, relative speed and return to rest.

## Replay a game take

The lab reads both capture formats. Version 2 saves the arc variation chosen for each gesture and the index and little finger knuckle positions. Version 1 uses the original arc and recorded finger bases. A frame hitch can shift the contact window and recovery later in the timeline.

Create an empty file named gesture-lab.enabled in the runner's logs folder before starting the game. Remove it before the next launch to turn recording off. The first eight accepted gestures per launch can each produce one gesture-*.csv file there. Completed recordings contain up to 256 samples of actor-relative pre-IK joint data, the planned contact frame, phase and blend weight. No video, audio or process addresses are stored. The pose hook appends to reserved memory and a background writer saves the file after the gesture.

    pwsh -File tools/gesture-lab/build.ps1 -Capture "path\to\gesture-....csv" -OutputPath "$HOME\Desktop\Gesture Replay.html"

Recorded takes use the original sample times and resolved targets so changes to the motion curves and IK can be compared on the same input. Captures start at the first successful pose update. A cancelled gesture may end early. After release the target stays at the last contact frame. Shoulder travel is displacement from the first sample. Target gap measures palm-center distance to the planned palm position. The disc sits one palm thickness behind it.

The mannequin illustrates the solver. It approximates the head, seat, non-striking limbs and finger shapes, and estimates knuckles if the game provided none. Game skinning, clothing, secondary deformation and collision with the other actor require an in-game check.
