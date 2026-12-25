import { fontFamily } from "tailwindcss/defaultTheme";

/** @type {import('tailwindcss').Config} */
export default {
  darkMode: ["class"],
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    container: { center: true, padding: "2rem", screens: { "2xl": "1400px" } },
    extend: {
      colors: {
        border: "hsl(var(--border))",
        ring: "hsl(var(--ring))",
        background: "hsl(var(--background))",
        foreground: "hsl(var(--foreground))",
        // Orange, as on the boxes.
        primary: {
          DEFAULT: "hsl(var(--primary))",
          foreground: "hsl(var(--primary-foreground))",
        },
        muted: {
          DEFAULT: "hsl(var(--muted))",
          foreground: "hsl(var(--muted-foreground))",
        },
        // Only for boxes.
        brand: {
          500: "#f97316",
          900: "#7c2d12",
        },
      },
      borderRadius: {
        lg: "var(--radius)",
        md: "calc(var(--radius) - 2px)",
        sm: "calc(var(--radius) - 4px)",
      },
      fontFamily: { sans: ["Inter", ...fontFamily.sans], code: ["Geist Mono", "monospace"] },
      maxWidth: { page: "80rem", text: "65ch" },
      keyframes: {
        open: { from: { height: "0" }, to: { height: "var(--radix-accordion-content-height)" } },
      },
      animation: { open: "open 0.2s ease-out" },
    },
  },
  plugins: [require("tailwindcss-animate")],
};
