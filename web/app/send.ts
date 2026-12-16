"use server";
import { revalidatePath } from "next/cache";
import { keep } from "./testimonials";

export type Sent = { done?: boolean; problem?: string; name?: string; about?: string; message?: string };

export async function send(_: Sent, form: FormData): Promise<Sent> {
  const text = (name: string) => String(form.get(name) ?? "").trim();
  const said = { name: text("name"), about: text("about"), message: text("message") };
  // Only a program fills this in: people don't see it. It is told the same as everyone.
  if (text("website")) return { done: true };
  const problem = said.name.length < 2 || said.name.length > 60 ? "Please give a name, of up to 60 letters."
    : said.about.length > 80 ? "Please describe yourself in up to 80 letters."
    : said.message.length < 20 || said.message.length > 600 ? "Please write between 20 and 600 letters."
    : /https?:|www\./i.test(Object.values(said).join(" ")) ? "Please leave links out."
    : null;
  if (problem) return { ...said, problem };
  switch (await keep({ ...said, about: said.about || null })) {
    case "kept":
      revalidatePath("/");
      return { done: true };
    case "too many": return { ...said, problem: "Many people are writing just now. Please try again in an hour." };
    default: return { ...said, problem: "It couldn’t be sent. Please try again later." };
  }
}
