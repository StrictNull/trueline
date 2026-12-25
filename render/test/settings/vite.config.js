// Settings as many apps have them: `__dirname` in a module, and plugins of its own that do more than build a component.
import { writeFileSync } from "node:fs";
import path from "node:path";

console.log("Setting up your project with a database.");
const note = (hook) => () => {
  console.log(`{ "hook": "${hook}" }`);
  writeFileSync(path.resolve(__dirname, "database.txt"), hook);
};

export default {
  resolve: { alias: { "@": path.resolve(__dirname, "./src") } },
  plugins: [
    { name: "a-database", enforce: "pre", config: note("config"), configResolved: note("configResolved"), buildStart: note("buildStart"), closeBundle: note("closeBundle") },
    {
      name: "a-price",
      configResolved(config) {
        this.root = config.root;
      },
      transform: (code, id) => (id.endsWith("price.jsx") ? code.replace("PRICE", "Paid") : null),
      configureServer: note("configureServer"),
    },
  ],
};
