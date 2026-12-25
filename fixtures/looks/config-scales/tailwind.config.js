import { fontFamily } from "tailwindcss/defaultTheme";

export default {
  theme: { extend: {
    colors: { primary: "#0f766e", border: "#cbd5e1", muted: "#475569" },
    borderRadius: { DEFAULT: "10px", lg: "14px" },
    fontFamily: { sans: ["Georgia", ...fontFamily.sans], mono: ["Courier New", "monospace"] },
    fontWeight: { medium: "550", bold: "800" },
    letterSpacing: { tight: "-0.01em", wide: "0.08em" },
    screens: { md: "700px" },
  } },
};
