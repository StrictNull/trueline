import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

export default defineConfig({
  root: here("lab"),
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: [
      { find: "@trueline/cn", replacement: here("lab/generated/trueline.ts") },
      { find: /^@trueline\/ui\/(.*)$/, replacement: `${here("components")}/$1.tsx` },
    ],
  },
});
