# Player prototype

A video inside a FlowZip window, under FlowZip's own controls on a frosted panel, as macOS has it. It answers
whether the player can be built this way; nothing of it is in the app.

    cargo run --release -- <a video or song>

From below: the video (`src/player.m`: mpv's picture if `libmpv` is there, else AVFoundation), a frosted panel
(`NSVisualEffectView`), and the page in `ui/`, which is transparent and says where the panel goes.
