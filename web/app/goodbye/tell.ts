"use server";
import { keepGoodbye } from "../testimonials";
import { isWhy } from "./why";

export type Told = { done?: boolean; problem?: string; why?: string; message?: string };

export async function tell(_: Told, form: FormData): Promise<Told> {
  const text = (name: string) => String(form.get(name) ?? "").trim();
  const why = text("why"), message = text("message"), version = text("version");
  // Only a program fills this in: people don't see it. It is told the same as everyone.
  if (text("website")) return { done: true };
  const said = { why, message };
  if (!isWhy(why) && !message) return { ...said, problem: "Please choose a reason, or write a few words." };
  if (message.length > 1000) return { ...said, problem: "Please write up to 1,000 letters." };
  switch (await keepGoodbye({ why: isWhy(why) ? why : null, message: message || null, version: /^\d+\.\d+\.\d+$/.test(version) ? version : null })) {
    case "kept": return { done: true };
    case "too many": return { ...said, problem: "Many people are writing just now. Please try again in an hour." };
    default: return { ...said, problem: "It couldn’t be sent. Please try again later." };
  }
}
