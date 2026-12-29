# Player prototype

A video inside a FlowZip window, under FlowZip's own controls on macOS 26's Liquid Glass. It answers
whether the player can be built this way; nothing of it is in the app.

    cargo run --release -- <a video or song>

From below: the video (`src/player.m`: mpv's picture if `libmpv` is there, else AVFoundation), Apple's glass
(`NSGlassEffectView`), and the page in `ui/`, which is transparent and says where the glass goes.
