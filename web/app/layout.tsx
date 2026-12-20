import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import "./globals.css";
import { Cursor } from "./Cursor";
import { Glide } from "./Glide";
import { Reveal } from "./Reveal";
import { SITE } from "./site";

const head = localFont({ src: "./fonts/space-grotesk-latin-wght-normal.woff2", variable: "--head", weight: "300 700" });
const body = localFont({ src: "./fonts/inter-latin-wght-normal.woff2", variable: "--body", weight: "100 900" });
const mono = localFont({ src: "./fonts/jetbrains-mono-latin-wght-normal.woff2", variable: "--mono", weight: "100 800" });
const hand = localFont({ src: "./fonts/caveat-latin-wght-normal.woff2", variable: "--hand", weight: "400 700" });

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

export const viewport: Viewport = { themeColor: "#0f0f11", colorScheme: "dark" };

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`${head.variable} ${body.variable} ${mono.variable} ${hand.variable}`}>
      <body>{children}<Glide /><Reveal /><Cursor /></body>
    </html>
  );
}
