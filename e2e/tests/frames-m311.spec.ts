/**
 * M311 frames: My games (/me) and the home of a signed-in user without a
 * team, at 390 and 1280 wide, plus a viewport-only reading-flow frame of each
 * (the page as opened, nothing expanded). Beside each full-page PNG the page's
 * HTML (scripts removed, styles inlined) is written for rubric-check.mjs.
 * Files go to $MISSION_FRAMES_DIR/<MISSION_FRAMES_SUB or "after">; unset, the
 * spec is a smoke test. The states with a linked Riot account need the Riot
 * stub (RIOT_STUB_URL, e2e/riot-stub.mjs) and are skipped without it.
 * Modelled on frames-m160.spec.ts.
 */
import fs from "node:fs";
import path from "node:path";
import { test, expect, authenticatePage } from "./fixtures";
import type { Page } from "@playwright/test";
import { navigateTo } from "./helpers";

const DIR = process.env.MISSION_FRAMES_DIR;
const SUB = process.env.MISSION_FRAMES_SUB || "after";
const STUB = process.env.RIOT_STUB_URL;
const SIZES = [
  { w: 390, h: 844 },
  { w: 1280, h: 800 },
];

async function dismissToasts(page: Page) {
  const buttons = page.locator("[data-toast] button[aria-label=Dismiss]");
  for (let i = 0; i < 6 && (await buttons.count()) > 0; i++) {
    await buttons.first().click({ timeout: 2000 }).catch(() => {});
    await page.waitForTimeout(150);
  }
}

/** The page as static HTML: no scripts, stylesheets inlined. */
async function staticHtml(page: Page): Promise<string> {
  return page.evaluate(() => {
    const css = Array.from(document.styleSheets)
      .map((s) => {
        try {
          return Array.from(s.cssRules).map((r) => r.cssText).join("\n");
        } catch {
          return "";
        }
      })
      .join("\n");
    const root = document.documentElement.cloneNode(true) as HTMLElement;
    root.querySelectorAll("script, link, style").forEach((n) => n.remove());
    const style = document.createElement("style");
    style.textContent = css;
    root.querySelector("head")?.appendChild(style);
    return "<!doctype html>\n" + root.outerHTML;
  });
}

async function frames(page: Page, name: string) {
  for (const s of SIZES) {
    await page.setViewportSize({ width: s.w, height: s.h });
    await page.waitForTimeout(500);
    const sw = await page.evaluate(() => document.documentElement.scrollWidth);
    expect.soft(sw, `${name} at ${s.w} is ${sw}px wide`).toBeLessThanOrEqual(s.w);
    if (!DIR) continue;
    const out = path.join(DIR, SUB);
    fs.mkdirSync(out, { recursive: true });
    await page.evaluate(() => window.scrollTo(0, 0)).catch(() => {});
    await page.waitForTimeout(200);
    await page.screenshot({ path: path.join(out, `${name}-${s.w}-flow.png`), fullPage: false });
    await page.screenshot({ path: path.join(out, `${name}-${s.w}.png`), fullPage: true });
    if (s.w === 1280) {
      fs.writeFileSync(path.join(out, `${name}.html`), await staticHtml(page));
    }
  }
}

async function open(page: Page, route: string) {
  await page.setViewportSize({ width: 1280, height: 800 });
  await navigateTo(page, route);
  await page.waitForTimeout(1200);
  await dismissToasts(page);
}

test.describe("M311 frames", () => {
  test.setTimeout(240_000);

  test("no team, no Riot account: home and My games", async ({ page }) => {
    await authenticatePage(page);
    await open(page, "/");
    await frames(page, "m311-home-unlinked");
    await open(page, "/me");
    await frames(page, "m311-me-unlinked");
  });

  test("My games with stored games (seed account)", async ({ page }) => {
    await page.goto("/auth/login");
    await page.fill("input[name=email]", "seed-alpha-top@example.com");
    await page.fill("input[name=password]", "seedpass123");
    await page.click("main button[type=submit]");
    const ok = await page
      .waitForURL((u) => new URL(u).pathname === "/", { timeout: 20000 })
      .then(() => true)
      .catch(() => false);
    test.skip(!ok && !process.env.CI, "no seed data");
    expect(ok, "the seed account signs in").toBe(true);
    await page.waitForTimeout(500);
    await open(page, "/me");
    await frames(page, "m311-me-games");
  });

  test("linked Riot account: syncing, then synced", async ({ page }) => {
    test.skip(!STUB, "needs the Riot stub");
    await authenticatePage(page);
    await navigateTo(page, "/profile");
    await page.locator("#profile-riot").fill(`Frames${Date.now()}n24#STUB`);
    await page.getByRole("button", { name: "Link account" }).click();
    await expect(page.locator("[data-riot]")).toContainText("Linked to", { timeout: 15000 });

    // The visit to the no-team home starts the sync.
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto("/");
    const notice = page.getByTestId("solo-sync-notice");
    await expect(notice).toContainText("Syncing", { timeout: 15000 });
    if (DIR) {
      const out = path.join(DIR, SUB);
      fs.mkdirSync(out, { recursive: true });
      await page.screenshot({ path: path.join(out, "m311-home-syncing-1280-flow.png") });
      await page.setViewportSize({ width: 390, height: 844 });
      await page.screenshot({ path: path.join(out, "m311-home-syncing-390-flow.png") });
    }
    await expect(notice).toContainText("synced", { timeout: 60000 });
    await frames(page, "m311-home-synced");
    await open(page, "/me");
    await expect(page.locator("[data-my-recent] tbody tr")).toHaveCount(20, { timeout: 15000 });
    await frames(page, "m311-me-synced");
  });
});
