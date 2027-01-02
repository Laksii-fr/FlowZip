"use client";
import { useActionState } from "react";
import { tell, type Told } from "./tell";
import { WHY } from "./why";

/** Why somebody uninstalled FlowZip, in their own words if they like. */
export function Goodbye({ why, version }: { why?: string; version?: string }) {
  const [told, action, sending] = useActionState<Told, FormData>(tell, { why });
  if (told.done) return <div className="goodbye" role="status"><h1>Thank you</h1><p className="lead">Every answer is read, and helps decide what is mended next.</p></div>;
  return (
    <form className="goodbye" action={action}>
      <h1>Why are you leaving us?</h1>
      <p className="lead">FlowZip is off your computer. If you have a moment, tell us what would have made you stay.</p>
      <fieldset key={told.why}>
        <legend>The main reason</legend>
        {Object.entries(WHY).map(([word, text]) => <label key={word}><input type="radio" name="why" value={word} defaultChecked={told.why === word} /><span>{text}</span></label>)}
      </fieldset>
      <label className="words">Anything else, if you like
        <textarea name="message" rows={5} maxLength={1000} defaultValue={told.message} />
      </label>
      <label className="trap" aria-hidden="true">Website <input name="website" tabIndex={-1} autoComplete="off" /></label>
      <input type="hidden" name="version" value={version ?? ""} />
      {told.problem && <p className="problem" role="alert">{told.problem}</p>}
      <div className="do"><button className="button" disabled={sending}>{sending ? "Sending" : "Send"}</button></div>
      <p className="small">Only this answer and FlowZip’s version{version ? ` (${version})` : ""} are sent. We can’t tell who wrote it, so please leave your name and address out.</p>
    </form>
  );
}
