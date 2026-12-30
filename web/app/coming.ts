/** One thing a person can do: its name, and what it does. */
export type Feature = [name: string, text: string];
export type Area = { name: string; features: Feature[] };

/** The next version, as the patch notes page shows it above the released ones. It goes away by itself
 * once this version or a later one is released. When something is finished, move it from `building`
 * to `done`; for the version after, write this anew. */
export const COMING: { version: string; headline: string; summary: string; done: Area[]; building: Area[] } = {
  version: "0.13.0",
  headline: "Watch, download and unpack in one app",
  summary: "The biggest update so far: videos play while they download, the player gets a full set of controls, and torrents, downloads and archives get tools you needed other programs for.",
  done: [
    {
      name: "Watch while it downloads",
      features: [
        ["Press Play right away", "Start a video or song while it is still on its way, from a link, a torrent or a web page such as YouTube. From a web page, Play comes up once the sound is there."],
        ["Skip ahead", "Jump to any point, and FlowZip fetches that part first. Only streams that sites send in pieces (HLS) come in order, so there you wait."],
        ["See what is there", "The timeline shows which parts are downloaded already."],
      ],
    },
    {
      name: "The player",
      features: [
        ["Go on where you stopped", "Close a film and it opens at the same place next time. Continue watching lists the ones you haven’t finished, with the time left."],
        ["The next episode", "Go to the next or previous file in the folder, or let the next one play by itself."],
        ["Equalizer", "Six bands and ready-made settings, such as More bass, Clear voices and Quiet evening."],
        ["Picture", "Change brightness, contrast, colour and shadows. Turn the picture, change its shape, or let it fill the window."],
        ["Repeat a part", "Mark where it starts and where it ends, and it plays over and over."],
        ["Save a picture", "Press S to keep what is on the screen as an image."],
        ["A small window on top", "Keep the video over your other windows while you do something else."],
        ["All of it in one menu", "Right-click the video for everything the player does, with the key for each."],
      ],
    },
    {
      name: "Updates",
      features: [
        ["Know sooner", "FlowZip notices a new version within about 10 minutes, and a notification tells you."],
        ["See what changed", "After an update, a button in the sidebar opens these patch notes."],
      ],
    },
  ],
  building: [
    {
      name: "Torrents",
      features: [
        ["A page for each torrent", "See its files, the people you share with and its trackers."],
        ["Your order, your limits", "Choose which files come first, and set a speed limit for each torrent."],
        ["Who you connect to", "Encrypt connections, load a blocklist, and ban single peers."],
        ["Make your own", "Turn your files into a torrent to share."],
        ["RSS feeds", "Follow a feed for new torrents."],
      ],
    },
    {
      name: "Downloads",
      features: [
        ["A schedule", "Set when a queue runs, and when it may use the full speed."],
        ["Whole playlists", "Download every video of a playlist at once."],
        ["Links you copy", "Copy a link, and FlowZip offers to download it."],
        ["Every link on a page", "List all links of a web page and pick the ones you want."],
        ["A limit for each download", "Slow one down so that the others get the speed."],
      ],
    },
    {
      name: "Archives",
      features: [
        ["Make 7z files", "Besides ZIP. RAR files can be opened, but not made."],
        ["Split large ones", "Cut an archive into parts of the size you need."],
        ["Change what is inside", "Edit an archive’s contents without unpacking all of it yourself."],
        ["Test and rescue", "Check whether an archive is whole, and get files out of a damaged ZIP."],
      ],
    },
    {
      name: "Extras",
      features: [
        ["Video tools", "Save a video’s sound as MP3, make a video smaller, or trim it."],
        ["A watched folder", "Drop something into a folder, and FlowZip takes it from there."],
        ["Free up space", "Find what takes up room, and clear it."],
        ["Your phone as a remote", "See and control your downloads from your phone."],
      ],
    },
  ],
};
