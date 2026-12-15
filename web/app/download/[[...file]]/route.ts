import { latestRelease, REPO } from "../../release";
import { fileFor } from "../../systems";

/** /download is the installer for the visitor's system, /download/linux-x64.deb is that file,
 * always of the latest version. GitHub sends it as an attachment, so the page stays open. */
export async function GET(request: Request, { params }: { params: Promise<{ file?: string[] }> }) {
  const { version, files } = await latestRelease();
  const asked = (await params).file?.join("/") ?? fileFor(request.headers.get("user-agent") ?? "")?.file;
  // A phone, or no such file: the page has all of them to choose from.
  const to = !asked ? "/#download" : Object.hasOwn(files, asked) ? files[asked].url : version ? "/#download" : `${REPO}/releases/latest`;
  return new Response(null, { status: 307, headers: { Location: to, "Cache-Control": "no-store" } });
}
