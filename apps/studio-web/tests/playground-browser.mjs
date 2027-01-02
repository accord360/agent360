// Run with an authenticated page on a disposable Studio instance and synthetic data.
// The caller must opt into a provider request. The test never publishes or sends to Slack.
import assert from "node:assert/strict";

export async function checkPlayground(page, { allowInference = false } = {}) {
  assert.equal(new URL(page.url()).hostname, "127.0.0.1");
  const button = (name) =>
    page.getByRole("button", { name, exact: true }).first();
  const chat = page.locator(".pg");
  const composer = chat.getByRole("textbox", { name: "Message", exact: true });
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
    await button("Open playground for GTM Bot").click();
    await composer.waitFor();
    assert.equal(await chat.locator("textarea").count(), 1);
    assert.equal(
      await chat.locator("select, .pg-inspector, .pg-modes, .pg-bar").count(),
      0,
    );
    assert.doesNotMatch(
      await chat.innerText(),
      /Instructions & model|Edit a draft|Isolated test|Try the qualification example/,
    );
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
        for (const control of [composer, button("Send message")]) {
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
    await button("Show threads").click();
    await page.getByRole("dialog").waitFor();
    await page.keyboard.press("Escape");
    await page.getByRole("dialog").waitFor({ state: "hidden" });
    await page.setViewportSize({ width: 1440, height: 940 });
    if (await composer.isDisabled()) {
      assert.match(await chat.innerText(), /Model access is unavailable/);
      assert(!allowInference, "Expected an authorized provider");
      return;
    }
    const prompt = "Briefly describe what Agent360 does for Rust engineers.";
    await composer.fill(prompt);
    await composer.press("Shift+Enter");
    assert.match(await composer.inputValue(), /\n/);
    const dismissed = page.waitForEvent("dialog");
    const enter = composer.press("Enter");
    const dialog = await dismissed;
    assert.match(dialog.message(), /instructions.*charges.*simulated/i);
    await dialog.dismiss();
    await enter;
    assert.equal(await chat.locator("article").count(), 0);
    assert.equal((await composer.inputValue()).trim(), prompt);
    if (!allowInference) return;
    page.once("dialog", (d) => d.accept());
    await button("Send message").click();
    const reply = chat.locator("section[data-status=completed]");
    await reply.waitFor({ timeout: 60000 });
    assert.doesNotMatch(await reply.innerText(), /Offline instruction probe/);
    await page.reload();
    await reply.waitFor();
    assert.equal(await chat.locator("article").count(), 1);
    await reply.getByText("View run", { exact: true }).click();
    await page.locator(".pg-report .pg-evidence").waitFor();
    await page.getByText("Return to reply", { exact: false }).click();
    await chat.locator("section[aria-current=true]").waitFor();
    await button("New thread").click();
    await chat.locator(".pg-empty").waitFor();
    assert.equal(await composer.inputValue(), "");
  } finally {
    await page.unroute("**/*", guard);
    assert.deepEqual(blocked, []);
  }
}

// Also usable with the offline agent interface fixture.
export async function checkAgentDestinations(page, denied = false) {
  const nav = page.getByRole("navigation", {name:"Agent destinations"});
  await nav.waitFor();
  if (denied) {
    await page.getByText(/Private chat requires/).waitFor();
    assert.equal(await page.locator(".pg textarea").count(),0);
    return;
  }
  for (const width of [1440, 320]) {
    await page.setViewportSize({ width, height: 900 });
    await page.locator(".pg textarea").waitFor();
    assert.equal(await page.locator(".pg h2").count(),1);
    const picker=nav.locator("select");
    if (width===320) {
      await picker.focus();
      await picker.press("t");
      await picker.press("e");
      await picker.press("Enter");
    } else {
      const tests=nav.getByRole("button",{name:"Tests",exact:true});
      await tests.focus();
      await tests.press("Enter");
    }
    await page.locator(".test-library").waitFor();
    await page.goBack();
    if (width===320 && new URL(page.url()).searchParams.get("tab")==="runs") await page.goBack();
    await page.locator(".pg textarea").waitFor();
    await page.reload();
    await page.locator(".pg textarea").waitFor();
    assert.equal(await picker.inputValue(),"Playground");
    assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  }
}
