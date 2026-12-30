import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import "./globals.css";
import { SITE } from "./site";

const inter = localFont({ src: "./fonts/inter-latin-wght-normal.woff2", weight: "100 900", variable: "--inter" });

const title = "FlowZip: free download manager, ZIP and RAR opener";
const description =
  "Free and open source, for Windows, Mac and Linux: download files, videos and torrents, open ZIP, RAR and 7z, make ZIPs, and install all your apps at once.";

export const metadata: Metadata = {
  metadataBase: new URL(SITE),
  title: { default: title, template: "%s | FlowZip" },
  description,
  applicationName: "FlowZip",
  alternates: { canonical: "/" },
  openGraph: { title, description, url: "/", siteName: "FlowZip", type: "website" },
  twitter: { card: "summary_large_image" },
};

export const viewport: Viewport = { themeColor: "#08090d", colorScheme: "light" };

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={inter.variable}>
      <body>{children}</body>
    </html>
  );
}
