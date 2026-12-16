/**
 * M311: solo sync on visit, against the Riot stub (e2e/riot-stub.mjs; the
 * server must run with RIOT_API_BASE_URL pointing at it, and RIOT_STUB_URL
 * names it here). Opening a page of a linked player fetches their new ranked
 * games in the background, once; nothing is asked again within ten minutes.
 */
import { test, expect } from "./fixtures";
import type { Page } from "@playwright/test";
import { captureErrors, filterRealErrors, navigateTo } from "./helpers";

const STUB = process.env.RIOT_STUB_URL;

async function calls(name: string) {
  const r = await fetch(`${STUB}/__stub/calls?name=${name}`);
  return (await r.json()) as { ids: number; match: number; timeline: number; league: number };
}

async function link(page: Page, name: string) {
  await navigateTo(page, "/profile");
  await page.locator("#profile-riot").fill(`${name}#STUB`);
  await page.getByRole("button", { name: "Link account" }).click();
  await expect(page.locator("[data-riot]")).toContainText("Linked to", { timeout: 15000 });
}

test.describe("solo sync on visit", () => {
  test.skip(!STUB, "needs the Riot stub (RIOT_STUB_URL)");
  test.setTimeout(120_000);

  test("opening My games syncs every ranked game once", async ({ authedPage: page }, info) => {
    const errors = captureErrors(page);
    const name = `Sync${Date.now()}w${info.workerIndex}n12`;
    await page.setViewportSize({ width: 1280, height: 800 });
    await link(page, name);
    await page.goto("/me");
    const notice = page.getByTestId("solo-sync-notice");
    await expect(notice).toContainText("Syncing 12 new games from Riot", { timeout: 15000 });
    await expect(notice).toContainText("12 new games synced", { timeout: 60000 });

    // The page refreshed itself: games, queue, role, core pool, standing.
    const rows = page.locator("[data-my-recent] tbody tr");
    await expect(rows).toHaveCount(12, { timeout: 15000 });
    await expect(rows.first().locator("[data-queue]")).toHaveText("Solo/Duo");
    await expect(page.getByTestId("main-role")).toHaveText("Mid, 11 of 12 games");
    await expect(page.locator("[data-core-champion]").first()).toHaveAttribute("data-core-champion", "Ahri");
    await expect(page.locator("[data-standing]")).toContainText("Gold II");
    expect(await calls(name)).toEqual({ ids: 1, match: 12, timeline: 12, league: 1 });

    // A second visit inside ten minutes asks Riot nothing.
    await navigateTo(page, "/me");
    await expect(rows).toHaveCount(12, { timeout: 15000 });
    await navigateTo(page, "/personal-learnings");
    await page.waitForTimeout(1500);
    expect(await calls(name)).toEqual({ ids: 1, match: 12, timeline: 12, league: 1 });

    // Opening a synced game asks Riot nothing; the others are champions.
    await navigateTo(page, "/me");
    await rows.first().getByRole("link", { name: "Details" }).click();
    await page.waitForURL("**/match/EUW1_*");
    await expect(page.locator('[data-player-cell="you"]')).toHaveCount(1, { timeout: 15000 });
    await expect(page.getByText("Syndra").first()).toBeVisible();
    expect((await calls(name)).match).toBe(12);
    expect(filterRealErrors(errors)).toHaveLength(0);
  });

  test("the start page and Learnings sync too; a core champion joins the pool on a click", async ({ authedPage: page }, info) => {
    const name = `Home${Date.now()}w${info.workerIndex}n5`;
    await link(page, name);
    await page.goto("/");
    const notice = page.getByTestId("solo-sync-notice");
    await expect(notice).toContainText("5 new games synced", { timeout: 60000 });

    await navigateTo(page, "/me");
    const ahri = page.locator('[data-core-champion="Ahri"]');
    await expect(ahri).toBeVisible({ timeout: 15000 });
    // Nothing joins the pool by itself.
    const add = ahri.getByTestId("add-core-champion");
    await expect(add).toBeVisible();
    await add.click();
    await expect(ahri).toContainText("In your pool", { timeout: 15000 });
    await navigateTo(page, "/champion-pool");
    await page.getByRole("tab", { name: /^Mid/ }).click();
    await expect(page.locator("main").getByText("Ahri", { exact: true }).locator("visible=true").first()).toBeVisible({ timeout: 15000 });
  });

  test("opening Learnings starts a sync", async ({ authedPage: page }, info) => {
    const name = `Learn${Date.now()}w${info.workerIndex}n3`;
    await link(page, name);
    await page.goto("/personal-learnings");
    await expect(page.getByTestId("solo-sync-notice")).toContainText("3 new games synced", { timeout: 60000 });
  });

  test("the button adds games from other queues, hidden until asked for", async ({ authedPage: page }, info) => {
    const name = `Button${Date.now()}w${info.workerIndex}n2`;
    await navigateTo(page, "/me");
    await expect(page.getByTestId("sync-my-games")).toBeDisabled({ timeout: 15000 });
    await link(page, name);
    // The visit to /me takes the one-minute cooldown, so press the button on
    // a page whose own visit request never reached the server.
    await page.route(/\/api\/visit_sync/, (r) => r.abort());
    await page.goto("/me");
    const button = page.getByTestId("sync-my-games");
    await expect(button).toBeEnabled({ timeout: 15000 });
    await page.waitForTimeout(500);
    await button.click();
    await expect(page.getByTestId("solo-sync-notice")).toContainText("3 new games synced", { timeout: 60000 });
    const rows = page.locator("[data-my-recent] tbody tr");
    await expect(rows).toHaveCount(2, { timeout: 15000 });
    await page.getByRole("switch", { name: "Show games from every queue" }).click();
    await expect(rows).toHaveCount(3, { timeout: 15000 });
    await expect(page.locator("[data-my-recent]")).toContainText("ARAM");
    // The second press inside a minute is refused in words.
    await button.click();
    await expect(page.getByText(/You synced a moment ago/)).toBeVisible({ timeout: 15000 });
  });
});
