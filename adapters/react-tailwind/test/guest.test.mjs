// An app has rules of its own, and some of them reach into the components: a ring for everything that has the focus, and a variant that
// means something else there.
import assert from "node:assert/strict";
import { test } from "node:test";
import { open } from "./page.mjs";

const it = open("guest.html", "#plain");

const ring = (locator) =>
  locator.evaluate(async (element) => {
    await Promise.all(element.getAnimations().map((animation) => animation.finished));
    const { outlineStyle, boxShadow } = getComputedStyle(element);
    return [outlineStyle, boxShadow.includes("0px 0px 0px 5px")];
  });

test("the ring of the app shows on a button", async () => {
  await it.page.keyboard.press("Tab");
  assert.deepEqual(await ring(it.page.locator("#plain")), ["solid", true]);
});

// The part that has the focus, and what is around it and shows that.
for (const [name, inner, frame] of [
  ["WithIcon", "input", "[data-slot=input-group]"],
  ["Phone", "input", "[data-slot=phone]"],
  ["NumberField", "input", "[data-slot=number-field]"],
  ["Combobox", "[data-slot=combobox-input]", "[data-slot=combobox]"],
  ["Multiple", "[data-slot=combobox-input]", "[data-slot=combobox]"],
  ["DatePicker", "input", "[data-slot=date-picker]"],
  ["Cards", "[role=radio]", "[data-slot=radio-group-card]"],
]) {
  test(`one ring around a field that is more than an input: ${name}`, async () => {
    const field = it.page.locator(`#${name} ${inner}`).first();
    await field.focus();
    await it.page.keyboard.press("Shift");
    assert.equal(await field.evaluate((element) => element.matches(":focus-visible")), true);
    assert.deepEqual(await ring(field), ["none", false]);
    assert.equal((await ring(it.page.locator(`#${name} ${frame}`).first()))[0], "solid");
  });
}

test("one ring around a card that is a link", async () => {
  const link = it.page.locator("#AsLink [data-slot=card-link]").first();
  await link.focus();
  assert.equal(await link.evaluate((element) => element.matches(":focus-visible")), true);
  assert.deepEqual(await ring(link), ["none", false]);
  assert.equal(await link.evaluate((element) => getComputedStyle(element, "::after").outlineStyle), "solid");
});

test("no ring in the window for searching", async () => {
  await it.page.locator("#FromButton button").first().click();
  const input = it.page.locator("[data-slot=command-input]");
  await input.waitFor();
  await it.page.keyboard.type("a");
  assert.deepEqual(await ring(input), ["none", false]);
  await it.page.keyboard.press("Escape");
  await input.waitFor({ state: "detached" });
});

/** Which options have a tick that shows. */
const ticked = (slot) =>
  it.page.locator(`[data-slot=${slot}]`).evaluateAll((all) =>
    all.filter((item) => getComputedStyle(item.querySelector("[data-slot$=indicator]")).visibility === "visible").map((item) => item.textContent),
  );

test("a tick beside the chosen option of a select", async () => {
  await it.page.locator("#Select [role=combobox]").click();
  await it.page.getByRole("option").first().waitFor();
  assert.deepEqual(await ticked("select-item"), ["Garden stage"]);
  await it.page.keyboard.press("Escape");
  await it.page.getByRole("option").first().waitFor({ state: "detached" });
});

test("a tick beside the chosen option of a combobox", async () => {
  const input = it.page.locator("#Combobox [data-slot=combobox-input]");
  await input.click();
  const option = it.page.getByRole("option").first();
  await option.waitFor();
  const name = await option.textContent();
  await option.click();
  await option.waitFor({ state: "detached" });
  await input.press("ArrowDown");
  await option.waitFor();
  assert.deepEqual(await ticked("combobox-item"), [name]);
  await it.page.keyboard.press("Escape");
});

test("a chosen row keeps its colour under the mouse", async () => {
  const row = it.page.locator("#Table [data-selected]").first();
  const color = () => row.evaluate((element) => getComputedStyle(element).backgroundColor);
  await it.page.mouse.move(0, 0);
  const before = await color();
  await row.hover();
  await it.page.waitForTimeout(400);
  assert.equal(await color(), before);
});

test("the ring of a tab is inside it, where the list cuts nothing off", async () => {
  const tab = it.page.locator("#Days [data-slot=tabs-tab]").first();
  await tab.focus();
  await it.page.keyboard.press("Shift");
  assert.deepEqual(await ring(tab), ["solid", false]);
  const [offset, width, own] = await tab.evaluate((element) => {
    const { outlineOffset, outlineWidth, outlineColor } = getComputedStyle(element);
    return [outlineOffset, outlineWidth, outlineColor !== "rgb(255, 0, 0)"];
  });
  assert.deepEqual([offset, width, own], ["-2px", "2px", true]);
});

for (const [name, inner, frame] of [
  ["WithIcon", "input", "[data-slot=input-group]"],
  ["Phone", "input", "[data-slot=phone]"],
  ["NumberField", "[data-slot=number-field-input]", "[data-slot=number-field]"],
  ["Combobox", "[data-slot=combobox-input]", "[data-slot=combobox]"],
  ["DatePicker", "[data-slot=date-picker-input]", "[data-slot=date-picker]"],
]) {
  test(`one box around a field that is more than an input: ${name}`, async () => {
    const look = (locator) =>
      locator.first().evaluate((element) => {
        const { backgroundColor, borderTopWidth, paddingTop, color } = getComputedStyle(element);
        return { background: backgroundColor, edge: borderTopWidth, space: paddingTop, color };
      });
    const outer = await look(it.page.locator(`#${name} ${frame}`));
    const field = await look(it.page.locator(`#${name} ${inner}`));
    assert.deepEqual(field, { background: "rgba(0, 0, 0, 0)", edge: "0px", space: "0px", color: outer.color });
  });
}

test("a field in a popover that opens from a group is a field of its own", async () => {
  await it.page.locator("#Filter button").click();
  const field = it.page.getByLabel("Lowest price");
  await field.waitFor();
  assert.ok((await field.boundingBox()).width > 100);
  assert.notEqual(await field.evaluate((element) => getComputedStyle(element).borderTopWidth), "0px");
  assert.ok((await it.page.getByLabel("Search", { exact: true }).evaluate((element) => getComputedStyle(element).borderTopWidth)) === "0px");
  // React tells the group about this press too.
  const box = it.page.getByRole("checkbox", { name: "Paid" });
  await box.click();
  assert.equal(await box.evaluate((element) => element.contains(document.activeElement)), true);
  await it.page.keyboard.press("Escape");
  await field.waitFor({ state: "detached" });
});

test("a field in a group of another library keeps its own space and ring", async () => {
  const field = it.page.locator("#Theirs input");
  const space = (locator) => locator.evaluate((element) => getComputedStyle(element).paddingInlineStart);
  assert.equal(await space(field), await space(it.page.locator("#Panel input")));
  await field.focus();
  await it.page.keyboard.press("Shift");
  assert.equal((await ring(field))[0], "solid");
});

test("a link in the text of a choice shows its own ring, and the choice shows none", async () => {
  await it.page.locator("#Terms a").focus();
  await it.page.keyboard.press("Shift");
  assert.equal((await ring(it.page.locator("#Terms a")))[0], "solid");
  assert.equal((await ring(it.page.locator("#Terms [data-slot=radio-group-card]")))[0], "none");
});

test("a link in the text of a choice can be pressed, and does not choose", async () => {
  await it.page.locator("#Terms a").click({ timeout: 3000 });
  assert.equal(new URL(it.page.url()).hash, "#terms");
  assert.equal(await it.page.locator("#Terms [role=radio]").getAttribute("aria-checked"), "false");
  await it.page.locator("#Terms [data-slot=radio-group-card]").click({ position: { x: 4, y: 4 } });
  assert.equal(await it.page.locator("#Terms [role=radio]").getAttribute("aria-checked"), "true");
});

test("a panel of an accordion cuts off no ring at its sides or above, and nothing scrolls sideways", async () => {
  const found = await it.page.locator("#Panel").evaluate((section) => {
    const [panel, title] = ["panel", "trigger"].map((part) => section.querySelector(`[data-slot=accordion-${part}]`));
    const [box, inner, above] = [panel, section.querySelector("input"), title].map((element) => element.getBoundingClientRect());
    const { overflowX, overflowY } = getComputedStyle(panel);
    const scroller = section.firstElementChild;
    return {
      cuts: [overflowX, overflowY],
      above: inner.top - box.top,
      start: inner.left - above.left,
      sideways: scroller.scrollWidth - scroller.clientWidth,
      pressed: title.contains(document.elementFromPoint(above.left + 20, above.bottom - 1)),
    };
  });
  assert.deepEqual(found, { cuts: ["visible", "clip"], above: 4, start: 0, sideways: 0, pressed: true });
});

test("a class for a chosen row wins, also under the pointer", async () => {
  const color = (locator) => locator.evaluate((element) => Promise.all(element.getAnimations().map((animation) => animation.finished)).then(() => getComputedStyle(element).backgroundColor));
  const usual = await color(it.page.locator("#Table [data-selected]").first());
  for (const row of await it.page.locator("#Late [data-selected]").all()) {
    const own = await color(row);
    assert.notEqual(own, usual);
    await row.hover();
    assert.equal(await color(row), own);
  }
});
