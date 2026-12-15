import type { NextConfig } from "next";

export default {
  // This folder is the site; the repository around it is the app.
  turbopack: { root: import.meta.dirname },
  poweredByHeader: false,
} satisfies NextConfig;
