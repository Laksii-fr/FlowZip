import type { Metadata } from "next";
import { REPO } from "../release";
import { Foot, Nav } from "../Shell";
import "./privacy.css";

export const metadata: Metadata = {
  title: "Privacy",
  description: "What the FlowZip app and its browser extension do with your data: it stays on your computer.",
  alternates: { canonical: "/privacy" },
};

export default function Privacy() {
  return (
    <>
      <Nav />
      <main className="wrap prose">
        <h1>Privacy</h1>
        <p className="lead">FlowZip has no account, no ads and no tracking. What you download is between you and the server it comes from.</p>

        <h2>The browser extension</h2>
        <p>When you download something, the extension tells the FlowZip app on the same computer:</p>
        <ul>
          <li>the file’s address, and where its redirects ended</li>
          <li>the address of the page it was on</li>
          <li>its size, and your browser’s name and version</li>
          <li>that site’s cookies, only if you turned on <b>Use my sign-ins</b></li>
        </ul>
        <p>It reads the links of a page only when you ask for <b>All links on this page</b>, and sends FlowZip the ones you choose. If you turn on <b>Work on web pages</b>, it also runs on the pages you visit, to notice when you click a magnet link and, in some versions, to put a button on videos. It sends nothing about a page until you click one of them.</p>
        <p>The app needs these to ask the server for the same file. They are sent to that server, as your browser would, and to nobody else. The extension itself sends nothing over the internet.</p>
        <p>Cookies are kept in memory while the app runs, and are never saved with your downloads. On their way to the app they are in a file that only your user account can read, and that is deleted as soon as the app has read it.</p>
        <p>You can turn <b>Use my sign-ins</b> off at any time, which also takes back the permission. Downloads in private windows are never sent to FlowZip.</p>

        <h2>The app</h2>
        <p>The app keeps your list of downloads and your settings on your computer. It connects to the servers of the files you download and, if you choose one, to your DNS service or proxy. It sends no statistics or crash reports.</p>
        <p><b>Reporting a problem</b> opens GitHub in your browser with what you wrote, FlowZip’s version and your system’s. FlowZip shows you all of it first, and nothing is sent until you post it there, where everyone can read it.</p>
        <p><b>When you uninstall it on Windows</b>, FlowZip asks why. If you choose <b>Tell us</b>, a page of this website opens with your answer and FlowZip’s version, and nothing is kept until you press <b>Send</b>.</p>
        <p><b>Torrents</b> work between the people who have the files. Everyone sharing the same torrent can see your IP address, and so can the trackers and the public network that help them find each other. A SOCKS5 proxy in the settings hides it from them. FlowZip connects to these only when you open or download a torrent.</p>
        <p><b>Links you copy</b> are looked at only if you turn that on. FlowZip then reads what you copy to see whether it is a link to a file, keeps none of it and sends it nowhere.</p>
        <p><b>Feeds</b> are asked for every half hour, from the sites whose feeds you added.</p>
        <p><b>The page for your phone</b> is off until you turn it on. It is served by your own computer, only inside your own network, at an address nobody can guess. It isn’t encrypted, so turn it on only in a network you trust.</p>
        <p><b>Films you watched</b> are remembered on your computer, to go on where you stopped. You can clear that list.</p>
        <p><b>Videos from web pages</b> are found by yt-dlp, a program FlowZip downloads from its makers the first time you want one, together with ffmpeg and Node.js. It contacts the site the video is on, as your browser would. FlowZip looks for newer versions of these programs now and then.</p>
        <p><b>The Apps page</b> asks your system’s package manager (winget, Homebrew or Flatpak) what is installed and what is new. It contacts its own sources, under its own terms. FlowZip also asks each app’s download server how large the installer is. This happens only when you open that page, and none of it is sent to us.</p>

        <h2>This website</h2>
        <p>The site sets no cookies and has no analytics. It is hosted by Vercel, and the downloads by GitHub, which see your IP address as any web server does.</p>
        <p>If you write a testimonial, your words, your name and what you do are kept in our database, at Supabase. They appear on the site at once. To have yours changed or removed, <a href={`${REPO}/issues`}>ask on GitHub</a>.</p>

        <p>If you say why you uninstalled FlowZip, your answer, FlowZip’s version and the time are kept in the same database, without your name or address. They aren’t published.</p>

        <h2>Questions</h2>
        <p>All of FlowZip’s code is <a href={REPO}>public</a>. If something here is unclear, <a href={`${REPO}/issues`}>ask on GitHub</a>.</p>
        <p className="small">Last changed on 3 January 2027.</p>
      </main>
      <Foot />
    </>
  );
}
