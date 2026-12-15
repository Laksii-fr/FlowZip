import type { Metadata, Viewport } from "next";
import localFont from "next/font/local";
import "./globals.css";

const head = localFont({ src: "./fonts/space-grotesk-latin-wght-normal.woff2", variable: "--head", weight: "300 700" });
const body = localFont({ src: "./fonts/inter-latin-wght-normal.woff2", variable: "--body", weight: "100 900" });
const mono = localFont({ src: "./fonts/jetbrains-mono-latin-wght-normal.woff2", variable: "--mono", weight: "100 800" });

const host = process.env.VERCEL_PROJECT_PRODUCTION_URL;
const title = "FlowZip: extract ZIPs while they download";
const description =
  "A free download manager for Windows, Mac and Linux that extracts ZIPs while they download. The archive never takes up space on your disk.";

export const metadata: Metadata = {
  metadataBase: new URL(host ? `https://${host}` : "http://localhost:3000"),
  title,
  description,
  alternates: { canonical: "/" },
  openGraph: { title, description, url: "/", siteName: "FlowZip", type: "website" },
  twitter: { card: "summary_large_image" },
};

export const viewport: Viewport = { themeColor: "#0f0f11", colorScheme: "dark" };

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`${head.variable} ${body.variable} ${mono.variable}`}>
      <body>{children}</body>
    </html>
  );
}
