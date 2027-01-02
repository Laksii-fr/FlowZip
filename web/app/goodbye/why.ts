/** Why somebody uninstalls FlowZip: the word its uninstaller puts into the address
 * (crates/flowzip-app/windows/installer/ui.nsh), and what it says there. */
export const WHY = {
  bug: "Something didn’t work",
  missing: "It lacks something I need",
  hard: "It was hard to use",
  other: "I use another program",
  once: "I only needed it once",
} as const;
export type Why = keyof typeof WHY;
export const isWhy = (word: unknown): word is Why => typeof word === "string" && Object.hasOwn(WHY, word);
