/** A line of blocks, lit where something is: `parts` are ranges from 0 to 1. */
export function Blocks({ parts, tint }: { parts: [number, number][]; tint: string }) {
  const lit = parts.filter(([a, b]) => b > a).map(([a, b]) => `transparent ${a * 100}%, ${tint} ${a * 100}%, ${tint} ${b * 100}%, transparent ${b * 100}%`).join(", ");
  return <span className="blocks" aria-hidden="true"><i style={{ backgroundImage: lit ? `linear-gradient(90deg, ${lit})` : "none" }} /></span>;
}
