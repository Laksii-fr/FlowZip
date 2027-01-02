/** One thing a person can do: its name, and what it does. */
export type Feature = [name: string, text: string];
export type Area = { name: string; features: Feature[] };

/** The next version, as the patch notes page shows it above the released ones. It goes away by itself
 * once this version or a later one is released. When something is finished, move it from `building`
 * to `done`, and leave that empty once nothing is left; for the version after, write this anew. */
export const COMING: { version: string; headline: string; summary: string; done: Area[]; building: Area[] } = {
  version: "0.15.0",
  headline: "Smoother from start to finish",
  summary: "Videos start cleanly, light and dark apply at once, and FlowZip tells you when a download is ready to use. It also gets easier to tell us when something is wrong.",
  done: [
    {
      name: "Downloads",
      features: [
        ["Know when it’s ready", "A small window in the corner says when a download is finished. Open it, play it, show its folder, or drag the file out."],
        ["Out of your way", "One window does for all of them, and it takes nothing away from what you are typing. You can turn it off in the settings."],
      ],
    },
    {
      name: "The player",
      features: [
        ["A clean start", "Videos begin on black. Before, the window could be seen through for a moment, and flashed in the colours behind it."],
        ["Turn a video", "Press R to turn it right, or Shift+R to turn it left. FlowZip remembers it for each video."],
      ],
    },
    {
      name: "Converting",
      features: [
        ["A smaller video, on Windows too", "Making a video smaller failed on Windows. Now it works."],
        ["Upright videos", "A video from a phone made smaller at 720p is now 720 wide, not 405."],
      ],
    },
    {
      name: "The look",
      features: [
        ["Light and dark, at once", "Choose one and every window follows. Before, a window could keep the look FlowZip had started with."],
      ],
    },
    {
      name: "Telling us",
      features: [
        ["Report a problem", "From the settings, or from a download that failed. You see everything that is sent before it goes, and you send it yourself on GitHub."],
        ["If you leave", "On Windows, the uninstaller asks why, if you want to say."],
      ],
    },
  ],
  building: [],
};
