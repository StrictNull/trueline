import { Component, createElement, Fragment } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { Direction } from "trueline:direction";

const edge = { display: "block", margin: "24px", font: "16px/1.5 sans-serif", color: "CanvasText", background: "Canvas", border: "1px solid" };

class Guard extends Component {
  state = { error: null };
  static getDerivedStateFromError(error) {
    return { error };
  }
  componentDidCatch(error) {
    window.trueline.crashes.push({ cell: this.props.cell, error: String(error?.message ?? error) });
  }
  render() {
    return this.state.error ? null : this.props.children;
  }
}

/** Every cell is as wide as the page, so an example gets the room it would have there. */
function Page({ module, cells }) {
  const dir = document.documentElement.dir || "ltr";
  return createElement(
    Direction,
    { direction: dir, dir },
    createElement("button", { "data-trueline": "before", style: edge }, "Before"),
    cells.map(({ example, props }, i) =>
      createElement(
        "div",
        { key: i, "data-cell": i, style: { padding: "24px" } },
        createElement(Guard, { cell: i }, createElement(module[example], { ...props, onClick: () => window.trueline.calls++ })),
      ),
    ),
    createElement("button", { "data-trueline": "after", style: edge }, "After"),
  );
}

function start(examples) {
  const trueline = window.trueline;
  let root, module;
  const render = (cells) => flushSync(() => root.render(createElement(Fragment, null, createElement(Page, { module, cells }))));
  trueline.examples = async (name) => {
    try {
      module = await examples[name]();
    } catch (error) {
      return { error: String(error?.message ?? error) };
    }
    return { names: Object.keys(module).filter((k) => typeof module[k] === "function" && (k === "default" || /^[A-Z]/.test(k))) };
  };
  trueline.mount = (cells) => {
    root?.unmount();
    root = createRoot(document.getElementById("root"));
    Object.assign(trueline, { crashes: [], calls: 0, clicks: 0, refs: [] });
    scrollTo(0, 0);
    render(cells);
  };
  trueline.update = render;
  trueline.ready = true;
}
