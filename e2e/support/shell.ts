import type { Page } from "@playwright/test";

/** Picks an entry of «Más», the menu with everything outside the three steps. */
export async function openFromMore(page: Page, name: string) {
  await page.locator(".more-menu > summary").click();
  await page.locator(".more-menu").getByRole("button", { name, exact: true }).click();
}
