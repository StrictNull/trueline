// The components in a form, in a real browser: what stops it, and what it sends.
import assert from "node:assert/strict";
import { test } from "node:test";
import { open } from "./page.mjs";

const it = open("forms.html", "form");

/** Sends a form, and gives what went out: `undefined` when the browser stopped it. */
async function send(id) {
  await it.page.evaluate((form) => delete window.sent?.[form], id);
  await it.page.locator(`#${id} button[type=submit]`).click();
  return it.page.evaluate((form) => window.sent?.[form], id);
}

for (const id of ["unnamed", "named", "in-field"]) {
  test(`a required choice stops the form until there is one: ${id}`, async () => {
    assert.equal(await send(id), undefined);
    await it.page.locator(`#${id}`).getByRole("radio", { name: "door" }).click();
    const sent = await send(id);
    assert.deepEqual(sent.map(([, value]) => value), ["door"]);
    if (id !== "unnamed") assert.equal(sent[0][0], "delivery");
  });
}

test("every part of a card can be pressed, and the pointer says so", async () => {
  const cards = it.page.locator("#cards [data-slot=radio-group-card]");
  const pointers = await cards.evaluateAll((all) =>
    all.map((card) => {
      const { right, bottom } = card.getBoundingClientRect();
      return getComputedStyle(document.elementFromPoint(right - 4, bottom - 4)).cursor;
    }),
  );
  assert.deepEqual(pointers, ["pointer", "not-allowed"]);
  const { width, height } = await cards.first().boundingBox();
  await cards.first().click({ position: { x: width - 4, y: height - 4 } });
  assert.equal(await it.page.getByRole("radio", { name: "Front row" }).isChecked(), true);
});

test("a choice that is not required does not stop it, and sends nothing without a name", async () => {
  assert.deepEqual(await send("optional"), []);
  await it.page.locator("#optional").getByRole("radio", { name: "door" }).click();
  assert.deepEqual(await send("optional"), []);
});

/** What a screen reader says about an input: its name, its description and whether it is wrong. */
const said = (input) =>
  input.evaluate((control) => {
    const words = (attribute) => (control.getAttribute(attribute) ?? "").split(" ").map((id) => document.getElementById(id)?.textContent ?? "");
    return [words("aria-labelledby").join(" "), words("aria-describedby").join(" "), control.getAttribute("aria-invalid")];
  });

for (const id of ["own", "own-id", "own-textarea"]) {
  test(`a control of the app belongs to the field around it: ${id}`, async () => {
    const input = it.page.locator(`#${id} [data-slot=own-input]`);
    assert.deepEqual(await said(input), ["Email", "The ticket goes here.", null]);
    await it.page.locator(`#${id} [data-slot=field-label]`).click();
    assert.equal(await input.evaluate((control) => control === document.activeElement), true, "a press on the label goes to the input");
    assert.equal(await send(id), undefined);
    assert.deepEqual(await said(input), ["Email", "The ticket goes here. Write your email address.", "true"]);
    await input.fill("kari@example.com");
    assert.deepEqual(await send(id), [["email", "kari@example.com"]]);
    assert.equal(await input.getAttribute("data-slot"), "own-input");
  });
}

test("the field sees what code does to an input of the app", async () => {
  const input = it.page.locator("#own-value input");
  assert.equal(await send("own-value"), undefined);
  assert.equal(await input.getAttribute("aria-invalid"), "true");
  await it.page.locator("#fill").click();
  assert.equal(await input.getAttribute("aria-invalid"), null);
  assert.deepEqual(await send("own-value"), [["email", "kari@example.com"]]);
  assert.deepEqual(await send("own-disabled"), []);
});
