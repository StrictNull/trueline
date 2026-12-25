// A contract as small as the format allows. `more` goes under accessibility.
export const contract = (role, more = {}, props = {}, states = ["rest", "focus"]) => ({
  contract: 1, name: "thing", summary: "", category: "actions", parts: { root: { required: true } }, props, states,
  tokens: { root: { background: "color.action.primary.bg", border: "color.border.control" } },
  accessibility: { role, name: { required: true }, focus: { visible: true }, ...more },
  guidance: { do: [], avoid: [] },
});

export const BUTTON = contract("button", { keys: { Enter: "activate", Space: "activate" } }, {}, ["rest", "hover", "focus", "pressed"]);
