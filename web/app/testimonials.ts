import "server-only";

/** The table is in supabase/testimonials.sql. Without both of these the website has no such section. */
const { SUPABASE_URL: at, SUPABASE_KEY: key } = process.env;
const table = at && key ? `${at.replace(/\/+$/, "")}/rest/v1/testimonials` : null;
const headers = { apikey: key ?? "", "Content-Type": "application/json", ...(key?.startsWith("eyJ") && { Authorization: `Bearer ${key}` }) };

export type Testimonial = { id: number; name: string; about: string | null; message: string };

/** Those that were approved, the newest first. None: there is nowhere to keep them, or it can't be asked. */
export async function testimonials(): Promise<Testimonial[] | null> {
  if (!table) return null;
  try {
    const answer = await fetch(`${table}?select=id,name,about,message&order=created_at.desc&limit=12`, { headers, next: { revalidate: 300 }, signal: AbortSignal.timeout(8000) });
    if (!answer.ok) throw new Error(`Supabase answered ${answer.status}: ${await answer.text()}`);
    return await answer.json();
  } catch (e) {
    console.error("No testimonials to show:", e);
    return null;
  }
}

/** Keep one until it is approved. */
export async function keep(one: Omit<Testimonial, "id">): Promise<"kept" | "too many" | "failed"> {
  if (!table) return "failed";
  try {
    const answer = await fetch(table, { method: "POST", headers: { ...headers, Prefer: "return=minimal" }, body: JSON.stringify(one), cache: "no-store", signal: AbortSignal.timeout(8000) });
    if (answer.ok) return "kept";
    const why = await answer.text();
    if (why.includes("P0001")) return "too many";
    throw new Error(`Supabase answered ${answer.status}: ${why}`);
  } catch (e) {
    console.error("A testimonial wasn't kept:", e);
    return "failed";
  }
}
