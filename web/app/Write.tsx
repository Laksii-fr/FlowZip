"use client";
import { useActionState, useRef } from "react";
import { type Sent, send } from "./send";

/** The button to write a testimonial, and the form for it. */
export function Write() {
  const dialog = useRef<HTMLDialogElement>(null);
  const [sent, action, sending] = useActionState<Sent, FormData>(send, {});
  return (
    <>
      <button className="button" type="button" onClick={() => dialog.current?.showModal()}>Write one</button>
      <dialog ref={dialog} className="write" aria-labelledby="write-title" onPointerDown={(e) => e.target === e.currentTarget && dialog.current?.close()}>
        {sent.done ? (
          <div className="thanks">
            <h2 id="write-title">Thank you</h2>
            <p>It is read before it appears here, which can take a few days.</p>
            <button className="button go" type="button" autoFocus onClick={() => dialog.current?.close()}>Close</button>
          </div>
        ) : (
          <form action={action}>
            <h2 id="write-title">How is FlowZip for you?</h2>
            <label>What you would tell a friend
              <textarea name="message" rows={5} required minLength={20} maxLength={600} defaultValue={sent.message} />
            </label>
            <div className="two">
              <label>Name <input name="name" required minLength={2} maxLength={60} autoComplete="name" defaultValue={sent.name} /></label>
              <label>What you do, if you like <input name="about" maxLength={80} placeholder="Photographer" defaultValue={sent.about} /></label>
            </div>
            <label className="trap" aria-hidden="true">Website <input name="website" tabIndex={-1} autoComplete="off" /></label>
            {sent.problem && <p className="problem" role="alert">{sent.problem}</p>}
            <p className="small">Your words, name and what you do will be public once they are approved. Nothing else is asked.</p>
            <div className="do">
              <button className="button" type="button" onClick={() => dialog.current?.close()}>Cancel</button>
              <button className="button go" disabled={sending}>{sending ? "Sending" : "Send"}</button>
            </div>
          </form>
        )}
      </dialog>
    </>
  );
}
