// An app often has dialogs of another library. Our popups have to work in there, and its popups in our dialogs.
import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, test } from "node:test";
import { open } from "./page.mjs";

const it = open("dialogs.html", "button");

for (const name of ["Native", "Trap", "Ours"]) {
  describe(`in a dialog: ${name}`, () => {
    let dialog;
    beforeEach(async () => {
      await it.page.getByRole("button", { name, exact: true }).click();
      dialog = it.page.getByRole("dialog", { name, exact: true });
      await dialog.waitFor();
    });
    afterEach(() => it.page.reload());

    test("a select with the mouse and with the keys", async () => {
      const select = dialog.getByRole("combobox", { name: "Delivery" });
      await select.click();
      await it.page.getByRole("option", { name: "At the door" }).click();
      assert.equal(await select.innerText(), "At the door");
      await it.page.getByRole("option").first().waitFor({ state: "detached" });
      await select.press("Enter");
      await it.page.getByRole("option", { name: "At the door" }).and(it.page.locator(":focus")).waitFor();
      await it.page.keyboard.press("ArrowUp");
      await it.page.keyboard.press("Enter");
      await it.page.getByRole("option").first().waitFor({ state: "detached" });
      assert.equal(await select.innerText(), "By email");
    });

    test("a combobox", async () => {
      const input = dialog.getByRole("combobox", { name: "Guest" });
      await input.fill("eri");
      await it.page.getByRole("option", { name: "Erik Solberg" }).click();
      assert.equal(await input.inputValue(), "Erik Solberg");
    });

    test("a calendar", async () => {
      const input = dialog.getByRole("textbox", { name: "Day" });
      await dialog.getByRole("button", { name: "Choose date" }).click();
      await it.page.getByRole("gridcell").filter({ hasText: /^15$/ }).click();
      assert.match(await input.inputValue(), /15/);
    });

    test("a menu", async () => {
      await dialog.getByRole("button", { name: "More" }).click();
      await it.page.getByRole("menuitem", { name: "Refund" }).click();
      assert.equal(await dialog.getByRole("status").innerText(), "refunded");
    });

    test("a popover, and Escape closes only that", async () => {
      await dialog.getByRole("button", { name: "Note" }).click();
      const text = it.page.getByRole("textbox", { name: "Text" });
      await text.click();
      await it.page.keyboard.type("Late");
      assert.equal(await text.inputValue(), "Late");
      await it.page.keyboard.press("Escape");
      await text.waitFor({ state: "detached" });
      assert.ok(await dialog.isVisible());
      await it.page.keyboard.press("Escape");
      await dialog.waitFor({ state: "hidden" });
    });

    test("a question on top, and Escape closes only that", async () => {
      await dialog.getByRole("button", { name: "Cancel the order" }).click();
      const question = it.page.getByRole("alertdialog");
      await question.getByRole("button", { name: "Keep it" }).click();
      await question.waitFor({ state: "detached" });
      assert.equal(await dialog.getByRole("status").innerText(), "kept");
      await dialog.getByRole("button", { name: "Cancel the order" }).click();
      await question.waitFor();
      await it.page.keyboard.press("Escape");
      await question.waitFor({ state: "detached" });
      assert.ok(await dialog.isVisible());
    });
  });
}

test("Escape in a list of another library leaves our dialog open", async () => {
  await it.page.getByRole("button", { name: "Ours", exact: true }).click();
  const dialog = it.page.getByRole("dialog", { name: "Ours" });
  await dialog.getByRole("button", { name: "Other list" }).click();
  const list = it.page.getByRole("listbox", { name: "Other" });
  await list.waitFor();
  await it.page.keyboard.press("Escape");
  await list.waitFor({ state: "detached" });
  await it.page.waitForTimeout(300);
  assert.ok(await dialog.isVisible());
  await it.page.keyboard.press("Escape");
  await dialog.waitFor({ state: "detached" });
});

test("a link closes the dialog that it is in", async () => {
  await it.page.getByRole("button", { name: "Ours", exact: true }).click();
  const dialog = it.page.getByRole("dialog", { name: "Ours" });
  await dialog.getByText("Next page").click();
  await dialog.waitFor({ state: "detached" });
});

test("without a dialog around it, a popup opens at the end of the page", async () => {
  await it.page.getByRole("button", { name: "Ours", exact: true }).click();
  await it.page.getByRole("dialog", { name: "Ours" }).waitFor();
  assert.equal(await it.page.locator("body > [data-base-ui-portal]").count(), 1);
});
