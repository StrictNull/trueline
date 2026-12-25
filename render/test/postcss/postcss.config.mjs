// Stands for the plugin of Tailwind, which looks for the folders in `source()` from the first stylesheet.
const plugin = {
  postcssPlugin: "faint",
  Once(root, { result }) {
    const { from } = result.opts;
    if (!from.includes("/src/app/")) throw root.error(`The \`source(../../src)\` does not exist from ${from}.`);
    root.append(".faint { color: #ddd }");
  },
};
export default { plugins: [plugin] };
