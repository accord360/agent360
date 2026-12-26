// Run with an authenticated Playwright Page in the disposable GTM fixture.
// Keep the browser, credentials and Compose lifecycle outside the test module.
import assert from "node:assert/strict";

export async function checkPlayground(page) {
  assert.equal(new URL(page.url()).hostname, "127.0.0.1");
  assert(
    !["3000", "3612"].includes(new URL(page.url()).port),
    "Use a disposable fixture port",
  );
  const button = (name) =>
    page.getByRole("button", { name, exact: true }).first();
  const click = async (name) => button(name).click();
  const articles = page.locator(".pg-log article");
  const composer = page.getByLabel("Test message", { exact: true });
  const completed = (i) =>
    articles.nth(i).getByText("completed", { exact: true }).last().waitFor();
  const side = () => page.locator(".pg-replies section[aria-current=true]");
  const blocked = [];
  const guard = async (route) => {
    const req = route.request();
    if (
      req.method() === "POST" &&
      /"action":"(playground|message-action|test-component|save|publish|source-[^"]+)"/.test(
        req.postData() || "",
      )
    ) {
      blocked.push("Unexpected published operation");
      return route.abort();
    }
    return route.fallback();
  };
  await page.route("**/*", guard);
  try {
    await page
      .getByRole("link", { name: "Agents", exact: true })
      .first()
      .click();
    await click("Open playground for GTM Bot");
    await composer.waitFor();
    const initial = await page.locator("body").innerText();
    assert(
      !/Continuation 1|Memory policies 2|Model definitions|agent360_src|Project components/.test(
        initial,
      ),
    );
    assert.match(initial, /Offline fixture/);
    assert.equal(await articles.count(), 0);
    await click("Try the qualification example");
    await composer.evaluate((e) =>
      e.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "Enter",
          isComposing: true,
          bubbles: true,
        }),
      ),
    );
    await composer.press("Shift+Enter");
    assert.match(await composer.inputValue(), /\n/);
    await composer.press("Enter");
    await completed(0);
    assert.match(await side().innerText(), /1 mocked/);
    await click("What is the next step?");
    await click("Send test message");
    await completed(1);
    assert.match(
      await side().innerText(),
      /previous result available but ignored/,
    );
    await page.reload();
    await completed(1);
    assert.equal(await articles.count(), 2);
    await page.getByText("Test memory", { exact: true }).click();
    assert.match(await page.locator(".pg-evidence").innerText(), /"seats": 12/);
    await click("What is the next step?");
    await click("Compare");
    await click("+ Reuse the verified seat count");
    await page.getByText("Review differences", { exact: true }).click();
    await click("Send test message");
    await completed(2);
    assert.equal(await articles.nth(2).locator("section").count(), 2);
    assert.match(await side().innerText(), /verified 12 seats/);
    await page.getByText("View run details", { exact: false }).click();
    await page.locator(".pg-report .pg-evidence").waitFor();
    assert.match(
      await page.locator(".pg-report").innerText(),
      /Assemble context/,
    );
    await page.getByText("Return to reply", { exact: false }).click();
    await completed(2);
    assert.match(await side().innerText(), /verified 12 seats/);
    for (const [width, height] of [
      [1440, 940],
      [1024, 800],
      [720, 470],
      [360, 780],
    ]) {
      await page.setViewportSize({ width, height });
      for (const colorScheme of ["light", "dark"]) {
        await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
        assert(
          await page.evaluate(
            () => document.documentElement.scrollWidth <= innerWidth,
          ),
        );
        for (const control of [
          composer,
          button("Send test message"),
          button("Compare"),
        ]) {
          const box = await control.boundingBox();
          assert(
            box &&
              box.x >= 0 &&
              box.y >= 0 &&
              box.x + box.width <= width &&
              box.y + box.height <= height,
          );
        }
      }
    }
    await page.locator(".pg-sides button").first().press("Enter");
    await side().filter({ hasText: "How many seats" }).waitFor();
    const details = button("Test details");
    await details.press("Enter");
    const drawer = page.getByRole("dialog");
    await drawer.waitFor();
    const colors = new Set();
    for (const colorScheme of ["light", "dark"]) {
      await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
      const result = await drawer.evaluate((e) => {
        const style = getComputedStyle(e);
        return [
          style.backgroundColor,
          style.color,
          e.scrollWidth <= e.clientWidth,
        ];
      });
      assert.notEqual(result[0], "rgba(0, 0, 0, 0)");
      assert.notEqual(result[0], result[1]);
      assert(result[2]);
      colors.add(result[0]);
    }
    assert.equal(colors.size, 2);
    await page.keyboard.press("Escape");
    await page.getByRole("dialog").waitFor({ state: "hidden" });
    await page.locator(".pg-mobile-details:focus").waitFor();
    assert(await details.evaluate((e) => document.activeElement === e));
    await composer.fill("Long synthetic question " + "x".repeat(600));
    await composer.press("Enter");
    await button("Stop").press("Enter");
    await articles.nth(3).getByText("stopped", { exact: true }).waitFor();
    await click("Retry with current settings");
    await completed(4);
    assert.equal(await articles.count(), 5);
    assert(
      await page
        .locator(".pg-log")
        .evaluate((e) => e.scrollWidth <= e.clientWidth),
    );
    await page.setViewportSize({ width: 1440, height: 940 });
    page.once("dialog", (d) => d.accept());
    await click("Delete thread");
    await button("Try the qualification example").waitFor();
    assert.equal(await articles.count(), 0);
  } finally {
    await page.unroute("**/*", guard);
    assert.deepEqual(blocked, []);
  }
}
