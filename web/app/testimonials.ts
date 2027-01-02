import "server-only";
import postgres from "postgres";
import { SAMPLES } from "./samples";

/** For a presentation on one's own computer, never where the website really is. */
export const presenting = process.env.PRESENT === "1" && !process.env.VERCEL;

/** Any Postgres. Without one the website has no such section. */
const { DATABASE_URL } = process.env;
const local = /@(localhost|127\.0\.0\.1)[:/]/.test(DATABASE_URL ?? "");
// Few connections, let go soon: each copy of the website has its own. Poolers know no prepared statements.
const sql = DATABASE_URL ? postgres(DATABASE_URL, { ssl: local ? false : "require", prepare: false, max: 2, idle_timeout: 20, connect_timeout: 10, onnotice: () => {} }) : null;

export type Testimonial = { id: number; name: string; about: string | null; message: string };

let there: Promise<unknown> | undefined;
/** The table, made the first time. Each one shows at once, until "approved" is unticked in the database. */
const table = (db: postgres.Sql) =>
  (there ??= db.begin(async (db) => {
    await db`create table if not exists testimonials (
      id integer generated always as identity primary key,
      name text not null check (char_length(name) between 2 and 60),
      about text check (char_length(about) <= 80),
      message text not null check (char_length(message) between 20 and 600),
      approved boolean not null default true,
      created_at timestamptz not null default now()
    )`;
    // They had to be approved at first.
    await db`alter table testimonials alter approved set default true`;
    // Supabase gives everyone a way to its tables: with this and no policy, nobody but the owner has one.
    await db`alter table testimonials enable row level security`;
  }).catch((e) => { there = undefined; throw e; }));

/** Those to show, the newest first. None: there is nowhere to keep them, or it can't be asked. */
export async function testimonials(): Promise<Testimonial[] | null> {
  if (presenting) return SAMPLES.map(([about, message], id) => ({ id, name: "Sample", about, message }));
  if (!sql) return null;
  try {
    await table(sql);
    return await sql<Testimonial[]>`select id, name, about, message from testimonials where approved order by created_at desc, id limit 60`;
  } catch (e) {
    console.error("No testimonials to show:", e);
    return null;
  }
}

/** Keep one. No more than twenty an hour, from everyone together: a flood ends here. */
export async function keep({ name, about, message }: Omit<Testimonial, "id">): Promise<"kept" | "too many" | "failed"> {
  if (!sql) return "failed";
  try {
    await table(sql);
    const kept = await sql`insert into testimonials (name, about, message) select ${name}, ${about}, ${message}
      where (select count(*) from testimonials where created_at > now() - interval '1 hour') < 20 returning id`;
    return kept.length ? "kept" : "too many";
  } catch (e) {
    console.error("A testimonial wasn't kept:", e);
    return "failed";
  }
}

let goodbyes: Promise<unknown> | undefined;
/** Why people uninstalled FlowZip. Read in the database: none of it is shown anywhere. */
const goodbyesTable = (db: postgres.Sql) =>
  (goodbyes ??= db.begin(async (db) => {
    await db`create table if not exists goodbyes (
      id integer generated always as identity primary key,
      why text check (char_length(why) <= 20),
      message text check (char_length(message) <= 1000),
      version text check (char_length(version) <= 20),
      created_at timestamptz not null default now()
    )`;
    await db`alter table goodbyes enable row level security`;
  }).catch((e) => { goodbyes = undefined; throw e; }));

/** Keep one. A flood ends here too. */
export async function keepGoodbye({ why, message, version }: { why: string | null; message: string | null; version: string | null }): Promise<"kept" | "too many" | "failed"> {
  if (!sql) return "failed";
  try {
    await goodbyesTable(sql);
    const kept = await sql`insert into goodbyes (why, message, version) select ${why}, ${message}, ${version}
      where (select count(*) from goodbyes where created_at > now() - interval '1 hour') < 100 returning id`;
    return kept.length ? "kept" : "too many";
  } catch (e) {
    console.error("A goodbye wasn't kept:", e);
    return "failed";
  }
}
