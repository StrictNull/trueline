// Every case is a named export of one file. This gives each of them an address of its own, as an example has in an app.
export default {
  plugins: [
    {
      name: "cases",
      resolveId: (id) => (/[/]cases[/]/.test(id) ? id : null),
      load: (id) => {
        const name = /[/]cases[/](\w+)$/.exec(id)?.[1];
        return name && `export { ${name} as default } from "/src/cases.jsx";`;
      },
    },
  ],
};
