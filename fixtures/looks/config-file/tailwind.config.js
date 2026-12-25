export default {
  darkMode: "class",
  content: ["./src/**/*.tsx"],
  theme: { extend: {
    colors: {
      border: "hsl(var(--border))", background: "hsl(var(--background))", foreground: "hsl(var(--foreground))",
      primary: { DEFAULT: "hsl(var(--primary))", foreground: "hsl(var(--primary-foreground))" },
      card: "hsl(var(--card))", chart: { 1: "hsl(var(--chart-1))" },
      brand: { 500: "#0f766e" },
    },
    borderRadius: { lg: "var(--radius)", md: "calc(var(--radius) - 2px)", sm: "calc(var(--radius) - 4px)" },
  } },
};
