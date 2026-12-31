"use client";

import Link from "next/link";
import { type ReactNode, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { Icon, Mark } from "../icons";
import { REPO } from "../release";
import { here, mb, type System, systemOf } from "../systems";

const FIRST: Record<System, string> = { Mac: "macos-universal.dmg", Windows: "windows-x64-setup.exe", Linux: "linux-x64.AppImage" };
const RUNS_ON: Record<System, string> = { Mac: "Mac, Apple silicon and Intel", Windows: "Windows 10 and 11", Linux: "Linux" };
const never = () => () => {};

/** One step, with a sketch of what is on the screen then; what to press has an amber ring. */
const Step = ({ title, text, children }: { title: string; text: ReactNode; children: ReactNode }) => <li><h3>{title}</h3><p>{text}</p><div className="sketch" aria-hidden="true">{children}</div></li>;

const OnMac = () => (
  <ol className="steps">
    <Step title="Drag it to Applications" text="Open the file you downloaded, then drag FlowZip onto the folder.">
      <div className="os"><span className="lights"><i /><i /><i /></span><div className="drag"><span><Mark />FlowZip</span><svg className="arrow" viewBox="0 0 60 24"><path d="M3 12h52m-10-9 10 9-10 9" /></svg><span><svg viewBox="0 0 96 78"><path d="M4 12a8 8 0 0 1 8-8h22l9 10h41a8 8 0 0 1 8 8v44a8 8 0 0 1-8 8H12a8 8 0 0 1-8-8z" fill="#6aa9ee" /><path d="M4 26h88v40a8 8 0 0 1-8 8H12a8 8 0 0 1-8-8z" fill="#8ec2f8" /><path d="M38 60l10-20 10 20M41.5 54h13" fill="none" stroke="#4d8dd6" strokeWidth="4" strokeLinecap="round" strokeLinejoin="round" /></svg>Applications</span></div></div>
    </Step>
    <Step title="Open it, then press Done" text={<>Your Mac says it couldn’t check FlowZip. That is expected. <b>Don’t move it to the Trash.</b></>}>
      <div className="os asks"><b>“FlowZip” Not Opened</b><span>Apple could not verify “FlowZip” is free of malware that may harm your Mac or compromise your privacy.</span><em className="press">Done</em><em>Move to Trash</em></div>
    </Step>
    <Step title="Choose Open Anyway" text={<>Open <b>System Settings</b>, then <b>Privacy &amp; Security</b>, and scroll down. Your Mac may ask for your password. You only do this once.</>}>
      <div className="os security"><b>Security</b><div><span>“FlowZip” was blocked to protect your Mac.</span><em className="press">Open Anyway</em></div></div>
    </Step>
  </ol>
);

const OnWindows = ({ name, version, msi }: { name: string; version: string | null; msi: boolean }) => (
  <ol className="steps">
    <Step title="Open the installer" text={<>It is in your browser’s downloads. If the browser asks first, choose <b>Keep</b>.</>}>
      <div className="os downloads"><b>Downloads</b><div><Mark /><span>{name}</span><em className="press">Open file</em></div></div>
    </Step>
    <Step title="Press More info, then Run anyway" text={<>Windows warns about apps it doesn’t know yet. <b>Run anyway</b> only shows after <b>More info</b>.</>}>
      <div className="os smart"><b>Windows protected your PC</b><span>Microsoft Defender SmartScreen prevented an unrecognised app from starting.</span><u className="press">More info</u><div><em className="press">Run anyway</em><em>Don’t run</em></div></div>
    </Step>
    <Step title="Press Install" text={msi ? "This one is for everybody on the computer, so Windows asks for an administrator." : "It is for you alone, so you don’t need an administrator. It takes a few seconds."}>
      <div className="os setup"><div><Mark /><span><b>FlowZip</b>{version && `Version ${version}`}</span></div><div><em>Cancel</em><em className="press">Install</em></div></div>
    </Step>
  </ol>
);

function Command({ lines }: { lines: string[] }) {
  const [copied, setCopied] = useState(false);
  const copy = () => navigator.clipboard.writeText(lines.join("\n")).then(() => setCopied(true), () => {});
  return <div className="command"><code>{lines.map((l) => <span key={l}>{l}</span>)}</code><button type="button" onClick={copy}>{copied ? "Copied" : "Copy"}</button></div>;
}

const OnLinux = ({ started, version, sizes, begin }: { started?: string; version: string | null; sizes: Sizes; begin: (file: string) => void }) => {
  const [arch, other] = started?.includes("arm64") ? ["arm64", "x64"] : ["x64", "arm64"];
  const name = (ext: string) => (version ? `FlowZip-${version}-linux-${arch}.${ext}` : `FlowZip-*-linux-${arch}.${ext}`);
  const ways = [
    ["AppImage", "AppImage", <>It runs on most systems. To play films, install <b>mpv</b> too.</>, [`chmod +x ${name("AppImage")}`, `./${name("AppImage")}`]],
    ["Debian and Ubuntu", "deb", "A smaller package that brings everything along.", [`sudo apt install ./${name("deb")}`]],
    ["Fedora", "rpm", "The same, as an .rpm.", [`sudo dnf install ./${name("rpm")}`]],
  ] as const;
  return (
    <>
      <ol className="steps ways">
        {ways.map(([title, ext, text, lines]) => {
          const file = `linux-${arch}.${ext}`;
          return <li key={ext}><h3>{title}</h3><p>{file === started && "This is the one you are getting. "}{text}</p><Command lines={[...lines]} /><a href={`/download/${file}`} onClick={() => begin(file)}>{file === started ? "Download it again" : `Download the ${ext === "AppImage" ? ext : `.${ext}`}`}{sizes[file] ? `, ${mb(sizes[file])}` : ""}</a></li>;
        })}
      </ol>
      <p className="other-arch">On {other === "arm64" ? "ARM" : "x64"}: {["AppImage", "deb", "rpm"].map((ext) => <a key={ext} href={`/download/linux-${other}.${ext}`} onClick={() => begin(`linux-${other}.${ext}`)}>{ext === "AppImage" ? ext : `.${ext}`}</a>)}</p>
    </>
  );
};

const WHY: Record<System, [string, string]> = {
  Mac: ["Why does my Mac warn me?", "Apple checks apps whose makers pay for a certificate. FlowZip is free and doesn’t have one yet, so your Mac can’t say who made it."],
  Windows: ["Why does Windows warn me?", "Windows trusts apps with a paid certificate, or ones many people already use. FlowZip is free, new and doesn’t have a certificate yet."],
  Linux: ["How do I know it is safe?", "Linux doesn’t warn you, but it is a good question to ask of any download."],
};

type Sizes = Record<string, number | undefined>;

/** The page for a computer, or for a phone: FlowZip doesn't run there. */
export function Getting({ version, sizes }: { version: string | null; sizes: Sizes }) {
  const mine = useSyncExternalStore(never, here, () => null);
  if (mine === "none") return <Phone />;
  return <Computer key={mine} mine={mine} version={version} sizes={sizes} />;
}

function Computer({ mine, version, sizes }: { mine: System | null; version: string | null; sizes: Sizes }) {
  const [started, setStarted] = useState<string>();
  const [picked, setPicked] = useState<System | null>(mine);
  const once = useRef(false);
  useEffect(() => {
    if (!mine || once.current) return;
    once.current = true;
    const asked = new URLSearchParams(location.search).get("file"), system = asked && systemOf(asked);
    if (!asked || !system) return;
    setPicked(system);
    // Coming back to the page, or loading it again, is no wish for the file again.
    if ((performance.getEntriesByType("navigation")[0] as PerformanceNavigationTiming | undefined)?.type !== "navigate") return;
    setStarted(asked);
    setTimeout(() => location.assign(`/download/${asked}`), 900);
  }, [mine]);

  const going = started !== undefined && systemOf(started) === picked;
  const file = going ? started : picked && FIRST[picked], size = file && mb(sizes[file]);
  const name = file && (version ? `FlowZip-${version}-${file}` : file);
  return (
    <main>
      <section className="night starting">
        <div className="wrap">
          <div className="ringed"><svg viewBox="0 0 148 148" aria-hidden="true"><circle cx="74" cy="74" r="70" />{going && <circle className="fills" cx="74" cy="74" r="70" pathLength="100" />}</svg><Mark /></div>
          <h1 role="status">{going || !picked ? "Your download is starting." : `FlowZip for ${picked}`}</h1>
          <p className="lead">{picked && <>FlowZip {version} for {file?.includes("arm64") ? "Linux on ARM" : RUNS_ON[picked]}{size && `, ${size.replace(" ", "\u00a0")}`}<br />{going && <>Nothing happening? <a href={`/download/${file}`}>Download it again</a></>}</>}</p>
          {picked && !going && <a className="button" href={`/download/${file}`} onClick={() => setStarted(file!)}>Download for {picked}</a>}
          {picked && <div className="systems"><span>Another computer?</span><div className="picker" role="group" aria-label="Your system">{(["Windows", "Mac", "Linux"] as const).map((s) => <button key={s} type="button" aria-pressed={s === picked} onClick={() => setPicked(s)}>{s}</button>)}</div></div>}
          {going && <div className="up-here"><b>Your browser keeps it up here</b><span>{name}</span></div>}
          <noscript><p className="lead">Without JavaScript, take it from <a href="/#download">the list of downloads</a>.</p></noscript>
        </div>
      </section>

      {picked && (
        <>
          <section className="wrap opens" id="open">
            <h2>{picked === "Linux" ? "Then run one command" : "Then open it in three steps"}</h2>
            {picked === "Mac" ? <OnMac /> : picked === "Windows" ? <OnWindows name={name!} version={version} msi={!!file?.endsWith(".msi")} /> : <OnLinux started={going ? started : undefined} version={version} sizes={sizes} begin={setStarted} />}
            <div className="why">
              <div><h2>{WHY[picked][0]}</h2><p>{WHY[picked][1]}</p></div>
              <ul>
                <li><Icon name="check" /><span><b>All of its code is public</b>Anyone can read it <a href={REPO}>on GitHub</a>.</span></li>
                <li><Icon name="check" /><span><b>You can check your file</b>Compare it with the <a href={`${REPO}/releases/latest`}>published checksums</a>.</span></li>
                <li><Icon name="check" /><span><b>No account, no ads, no tracking</b>What it sends, and to whom, is on the <Link href="/privacy">privacy page</Link>.</span></li>
              </ul>
            </div>
          </section>

          <section className="grey" id="next">
            <div className="wrap firsts">
              <h2>First things to try</h2>
              <div>
                <article><h3>Paste a link</h3><p>Copy any download link, magnet link or video page, and paste it at the top of FlowZip.</p><div className="field" aria-hidden="true"><span>Paste a link, or search</span><em>Download</em></div></article>
                <article><h3>Connect your browser</h3><p>In FlowZip: <b>Settings</b>, <b>Browsers</b>. Downloads then go to FlowZip by themselves.</p><div className="logos-row">{["Chrome", "Edge", "Brave", "Opera", "Vivaldi"].map((b) => <img key={b} src={`/logos/${b.toLowerCase()}.svg`} alt={b} width={46} height={46} loading="lazy" />)}</div></article>
                {picked === "Linux"
                  ? <article><h3>Open an archive</h3><p>Drop a ZIP, RAR or 7z on FlowZip’s window. Take all of it, or only the files you want.</p><Archives /></article>
                  : <article><h3>Let it open your archives</h3><p>In FlowZip: <b>Settings</b>, <b>Archives</b>. A double-click on a ZIP or RAR then opens it here.</p><Archives /></article>}
              </div>
              <p className="stuck">Stuck? <a href={`${REPO}/issues`}>Tell us what happened</a>.</p>
            </div>
          </section>
        </>
      )}
    </main>
  );
}

const Archives = () => <div className="archives" aria-hidden="true"><i>ZIP</i><i>RAR</i><i>7Z</i></div>;

/** On a phone it helps to get the page to the computer. */
function Phone() {
  const [copied, setCopied] = useState(false);
  const address = "https://www.flowzip.site";
  const copy = () => navigator.clipboard.writeText(address).then(() => setCopied(true), () => {});
  const send = () => (navigator.share ? navigator.share({ title: "FlowZip", url: address }).catch(() => {}) : copy());
  return (
    <main>
      <section className="night starting phone">
        <div className="wrap">
          <Mark />
          <h1>FlowZip is for your computer.</h1>
          <p className="lead">It runs on Windows, Mac and Linux, not on phones. Send yourself the link and open it there.</p>
          <div className="send"><button type="button" className="button" onClick={send}>Send me the link</button><button type="button" className="button" onClick={copy}>{copied ? "Copied" : "Copy the link"}</button></div>
          <p>Or type this into your computer’s browser:</p>
          <p><b>flowzip.site</b></p>
        </div>
      </section>
      <section className="wrap at-home"><h2>Already have it at home?</h2><p>Your phone can control FlowZip on your computer: see your downloads, add links, pause and resume. In FlowZip, open <b>Settings</b>, <b>App</b>, turn it on, and point your camera at the code.</p></section>
    </main>
  );
}
