/*
 * End-to-end browser verification for Manja CRM.
 *
 * Run against a seeded app:
 *   BASE_URL=http://127.0.0.1:8080 CHROME_PATH=/path/to/chrome node tests/e2e/crm.e2e.js
 *
 * Requires `playwright-core` (see tests/e2e/package.json). The script drives a
 * real browser through signup, CRUD, notes, stage changes, Kanban drag-and-drop,
 * task completion, settings, archive, logout, and cross-workspace isolation.
 */
const fs = require("node:fs");
const path = require("node:path");
const { chromium } = require("playwright-core");

const BASE_URL = (process.env.BASE_URL || "http://127.0.0.1:8080").replace(/\/$/, "");
const CHROME_PATH = process.env.CHROME_PATH || "";
const SCREENSHOT_DIR = process.env.SCREENSHOT_DIR || "";
const VIEWPORT = { width: 1440, height: 960 };

function check(condition, message) {
  if (!condition) throw new Error(message);
}

function isoDate(daysFromNow) {
  const d = new Date();
  d.setDate(d.getDate() + daysFromNow);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

async function pathIs(page, regex, action) {
  await Promise.all([page.waitForURL((url) => regex.test(url.pathname)), action()]);
}

async function waitFlash(page, text) {
  await page.waitForURL((url) => (url.searchParams.get("flash") || "").includes(text));
  // App pages use a notice; auth pages use an inline success alert.
  const banner = page.locator(".notice-message, .alert-success").first();
  await banner.waitFor({ timeout: 10000 });
  const flash = await banner.innerText();
  check(flash.includes(text), `expected flash containing "${text}", got "${flash}"`);
}

function idFromURL(page) {
  return new URL(page.url()).pathname.split("/").filter(Boolean).pop();
}

async function assertNoPageOverflow(page, label, failures) {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  if (overflow > 1) failures.push(`${label}: horizontal overflow ${overflow}px`);
}

async function login(page, email, password) {
  await page.goto(`${BASE_URL}/login`);
  await page.fill("#login-email", email);
  await page.fill("#login-password", password);
  await page.locator(".auth-form button[type=submit]").click();
  await page.waitForURL((url) => url.pathname === "/dashboard");
}

async function main() {
  const browser = await chromium.launch({
    executablePath: CHROME_PATH || undefined,
    headless: true,
    args: ["--no-sandbox"],
  });

  const errors = [];
  const notes = [];
  const layoutFailures = [];
  let demoContext;

  try {
    /* ------------------------------------------------------------------ */
    /* Demo workspace: login validation, read-only tour, screenshots       */
    /* ------------------------------------------------------------------ */
    const demo = await browser.newContext({ viewport: VIEWPORT, deviceScaleFactor: 1 });
    demoContext = demo;
    const page = await demo.newPage();
    page.on("console", (message) => {
      // Intentional 401/404 responses appear here as resource-load errors; JS errors are still captured.
      if (message.type() === "error" && !message.text().startsWith("Failed to load resource")) {
        errors.push(`demo console: ${message.text()}`);
      }
    });
    page.on("pageerror", (error) => errors.push(`demo pageerror: ${error.message}`));

    await page.goto(`${BASE_URL}/login`);
    if (SCREENSHOT_DIR) {
      fs.mkdirSync(SCREENSHOT_DIR, { recursive: true });
      await page.waitForTimeout(500); // let the showcase entrance settle before capturing
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "login.png"), fullPage: true });
    }

    await page.fill("#login-password", "definitely-wrong");
    const passwordToggle = page.locator('[data-password-toggle="#login-password"]');
    await passwordToggle.click();
    check((await page.getAttribute("#login-password", "type")) === "text", "password toggle should reveal the password");
    check((await passwordToggle.innerText()).trim() === "Hide", "password toggle should switch its label to Hide");
    await passwordToggle.click();
    check((await page.getAttribute("#login-password", "type")) === "password", "password toggle should mask the password again");
    check((await passwordToggle.innerText()).trim() === "Show", "password toggle should switch its label back to Show");

    await page.fill("#login-email", "demo@manja.app");
    await page.locator(".auth-form button[type=submit]").click();
    await page.locator(".alert-error").waitFor();
    check((await page.locator(".alert-error").innerText()).includes("Incorrect email or password"), "invalid login should show a generic error");
    check(new URL(page.url()).pathname === "/login", "invalid login should stay on /login");

    await page.fill("#login-password", "manja-demo");
    await page.locator(".auth-form button[type=submit]").click();
    await page.waitForURL((url) => url.pathname === "/dashboard");
    await page.locator("h1").filter({ hasText: "Jordan" }).waitFor();
    check((await page.title()).includes("Dashboard"), "dashboard title mismatch");
    check(await page.locator(".extension-widget").filter({ hasText: "Stale deals" }).isVisible(), "stale-deals extension widget should render on the dashboard");
    await assertNoPageOverflow(page, "dashboard", layoutFailures);
    if (SCREENSHOT_DIR) {
      // A taller viewport keeps the fixed sidebar intact and fits the full dashboard.
      await page.setViewportSize({ width: 1440, height: 1400 });
      await page.waitForTimeout(600); // wait for the short dashboard entrance to finish
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "dashboard.png"), fullPage: false });
      await page.setViewportSize(VIEWPORT);
    }
    notes.push("demo login, invalid-password error, dashboard rendered");

    // Command palette: Ctrl/Cmd+K opens the daisyUI modal; HTMX loads live results.
    await page.keyboard.press("Control+K");
    const palette = page.locator("#command-palette");
    await palette.waitFor({ state: "visible" });
    await page.locator("#command-input").fill("Acme");
    const commandResults = page.locator("#command-results");
    await commandResults.locator(".command-result").filter({ hasText: "Acme Robotics" }).first().waitFor();
    check((await commandResults.locator(".command-result").filter({ hasText: "Acme fleet expansion" }).count()) >= 1, "command palette should find matching opportunities");
    check((await commandResults.locator(".command-result").filter({ hasText: "Maya Chen" }).count()) >= 1, "command palette should find matching people");
    if (SCREENSHOT_DIR) {
      await page.waitForTimeout(220);
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "command-palette.png"), fullPage: false });
    }
    await page.keyboard.press("Escape");
    await palette.waitFor({ state: "hidden" });
    notes.push("command palette opened with Ctrl+K, loaded live HTMX results, and closed with Escape");

    await page.goto(`${BASE_URL}/companies`);
    await page.getByRole("link", { name: /Acme Robotics/ }).first().waitFor();
    await assertNoPageOverflow(page, "companies", layoutFailures);
    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "companies.png"), fullPage: false });
    }
    await page.getByRole("link", { name: /Acme Robotics/ }).first().click();
    await page.waitForURL((url) => /^\/companies\/[0-9a-f-]{36}$/.test(url.pathname));
    await page.locator("h1").filter({ hasText: "Acme Robotics" }).waitFor();
    check(await page.getByText("Maya Chen").first().isVisible(), "company page should list Maya Chen");
    check(await page.getByText("Acme fleet expansion").first().isVisible(), "company page should list Acme fleet expansion");
    await assertNoPageOverflow(page, "company detail", layoutFailures);

    await page.goto(`${BASE_URL}/people`);
    await page.getByRole("link", { name: /Maya Chen/ }).first().click();
    await page.waitForURL((url) => /^\/people\/[0-9a-f-]{36}$/.test(url.pathname));
    await page.locator("h1").filter({ hasText: "Maya Chen" }).waitFor();
    check(await page.getByText("VP, Operations").first().isVisible(), "person page should show job title");
    await assertNoPageOverflow(page, "person detail", layoutFailures);

    await page.goto(`${BASE_URL}/opportunities`);
    await page.locator(".board-col").first().waitFor();
    check((await page.locator(".board-col").count()) === 6, "board should render six pipeline stages");
    check((await page.locator(".deal-card").count()) >= 10, "board should render seeded deals");
    await assertNoPageOverflow(page, "opportunity board", layoutFailures);
    if (SCREENSHOT_DIR) {
      await page.setViewportSize({ width: 1920, height: 1000 });
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "opportunities-board.png"), fullPage: false });
      await page.setViewportSize(VIEWPORT);
    }
    await page.getByRole("link", { name: /Table/ }).click();
    await page.waitForURL((url) => url.searchParams.get("view") === "table");
    await page.locator("table.data-table").waitFor();
    await assertNoPageOverflow(page, "opportunity table", layoutFailures);

    await page.getByRole("link", { name: /Calendar/ }).click();
    await page.waitForURL((url) => url.searchParams.get("view") === "calendar");
    await page.locator(".calendar-card").waitFor();
    const calendarDayCount = await page.locator(".calendar-day").count();
    check(calendarDayCount >= 28 && calendarDayCount % 7 === 0, `calendar should render full weeks, got ${calendarDayCount} days`);
    check((await page.locator(".calendar-toolbar-title h2").innerText()).trim().length > 0, "calendar should show the month label");
    await assertNoPageOverflow(page, "opportunity calendar", layoutFailures);
    if (SCREENSHOT_DIR) {
      await page.waitForTimeout(300);
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "calendar.png"), fullPage: false });
    }
    notes.push("calendar view rendered a full Monday-first month grid without overflow");

    await page.goto(`${BASE_URL}/tasks`);
    await page.locator(".task-list").waitFor();
    check((await page.locator(".task-item").count()) > 0, "tasks should render seeded tasks");
    await assertNoPageOverflow(page, "tasks", layoutFailures);
    if (SCREENSHOT_DIR) {
      await page.screenshot({ path: path.join(SCREENSHOT_DIR, "tasks.png"), fullPage: false });
    }

    await page.goto(`${BASE_URL}/settings`);
    await page.locator(".stage-settings-item").first().waitFor();
    check((await page.locator(".stage-settings-item").count()) === 6, "settings should list six stages");
    await assertNoPageOverflow(page, "settings", layoutFailures);
    notes.push("demo records, board, table, tasks, and settings rendered without overflow");

    /* ------------------------------------------------------------------ */
    /* New workspace: full CRUD workflow                                   */
    /* ------------------------------------------------------------------ */
    const owner = await browser.newContext({ viewport: VIEWPORT, deviceScaleFactor: 1 });
    const app = await owner.newPage();
    app.on("console", (message) => {
      if (message.type() === "error" && !message.text().startsWith("Failed to load resource")) {
        errors.push(`app console: ${message.text()}`);
      }
    });
    app.on("pageerror", (error) => errors.push(`app pageerror: ${error.message}`));

    const stamp = Date.now();
    const email = `e2e+${stamp}@manja.test`;
    const password = "e2e-password-123";
    await app.goto(`${BASE_URL}/signup`);
    await app.fill("#signup-name", "Nadia Hassan");
    await app.fill("#signup-email", email);
    await app.fill("#signup-workspace", "E2E Workspace");
    await app.fill("#signup-password", password);
    await pathIs(app, /^\/dashboard$/, () => app.locator(".auth-form button[type=submit]").click());
    await waitFlash(app, "Welcome to Manja CRM");
    check(await app.locator("h1").filter({ hasText: "Nadia" }).isVisible(), "new workspace greeting should use signup name");
    notes.push("signup created a fresh workspace and authenticated the owner");

    // Settings: toggle an extension off and on, then add a custom dropdown field.
    await app.goto(`${BASE_URL}/settings`);
    const staleWidgetSetting = app.locator(".extension-settings-item").filter({ hasText: "Stale deals" });
    const staleWidgetToggle = staleWidgetSetting.locator('input[type="checkbox"]');
    check(await staleWidgetToggle.isChecked(), "stale-deals extension should be enabled by default");
    await staleWidgetToggle.click();
    await waitFlash(app, "Extension disabled.");
    check(!(await app.locator(".extension-settings-item").filter({ hasText: "Stale deals" }).locator('input[type="checkbox"]').isChecked()), "stale-deals toggle should switch off");
    await app.goto(`${BASE_URL}/dashboard`);
    check((await app.locator(".extension-widget").count()) === 0, "disabled extension widget should not render on the dashboard");
    await app.goto(`${BASE_URL}/settings`);
    await app.locator(".extension-settings-item").filter({ hasText: "Stale deals" }).locator('input[type="checkbox"]').click();
    await waitFlash(app, "Extension enabled.");
    notes.push("extension toggle disabled and re-enabled the stale-deals widget for the workspace");

    await app.selectOption("#field-entity", "opportunity");
    await app.fill("#field-label", "Renewal risk");
    await app.selectOption("#field-type", "select");
    await app.fill("#field-options", "Low, Medium, High");
    await pathIs(app, /^\/settings$/, () => app.getByRole("button", { name: /Add field/ }).click());
    await waitFlash(app, "Custom field added.");
    check(await app.getByText("Renewal risk").first().isVisible(), "new custom field should appear in settings");
    check(await app.getByText("cf_renewal_risk").first().isVisible(), "custom field key should be visible in settings");
    if (SCREENSHOT_DIR) {
      await app.locator("#custom-fields").scrollIntoViewIfNeeded();
      await app.waitForTimeout(250);
      await app.screenshot({ path: path.join(SCREENSHOT_DIR, "settings.png"), fullPage: false });
    }
    notes.push("custom opportunity field created in Settings with dropdown options");

    // Create company
    await app.goto(`${BASE_URL}/companies/new`);
    await app.fill("#company-name", "E2E Labs");
    await app.fill("#company-domain", "https://e2elabs.test/");
    await app.fill("#company-industry", "Software");
    await app.fill("#company-employees", "25");
    await app.fill("#company-city", "Berlin");
    await app.fill("#company-country", "Germany");
    await app.fill("#company-description", "A test account created by the browser verification workflow.");
    await pathIs(app, /^\/companies\/[0-9a-f-]{36}$/, () => app.getByRole("button", { name: /Create company/ }).click());
    await waitFlash(app, "Company created.");
    const companyID = idFromURL(app);
    check(await app.locator("h1").filter({ hasText: "E2E Labs" }).isVisible(), "company detail should show new company");

    // Edit company
    await app.locator('a[href$="/edit"]').first().click();
    await app.waitForURL((url) => url.pathname.endsWith("/edit"));
    await app.fill("#company-name", "E2E Labs Updated");
    await pathIs(app, /^\/companies\/[0-9a-f-]{36}$/, () => app.getByRole("button", { name: /Save changes/ }).click());
    await waitFlash(app, "Company updated.");
    check(await app.locator("h1").filter({ hasText: "E2E Labs Updated" }).isVisible(), "company rename should be reflected");

    // Add person with company preselected
    await app.locator(`a[href="/people/new?company_id=${companyID}"]`).first().click();
    await app.waitForURL((url) => url.pathname === "/people/new");
    check((await app.inputValue("#person-company")) === companyID, "new person form should preselect the company");
    await app.fill("#person-first-name", "Nadia");
    await app.fill("#person-last-name", "Hassan");
    await app.fill("#person-job-title", "Head of Operations");
    await app.fill("#person-email", "nadia@e2elabs.test");
    await app.fill("#person-phone", "+49 30 555 0100");
    await pathIs(app, /^\/people\/[0-9a-f-]{36}$/, () => app.getByRole("button", { name: /Add person/ }).click());
    await waitFlash(app, "Person added.");
    const personID = idFromURL(app);
    check(await app.locator("h1").filter({ hasText: "Nadia Hassan" }).isVisible(), "person detail should show new contact");
    await app.goto(`${BASE_URL}/companies/${companyID}`);
    check(await app.getByRole("link", { name: /Nadia Hassan/ }).first().isVisible(), "company record should link the new person");

    // Add opportunity with company preselected
    await app.locator(`a[href="/opportunities/new?company_id=${companyID}"]`).first().click();
    await app.waitForURL((url) => url.pathname === "/opportunities/new");
    check((await app.inputValue("#opp-company")) === companyID, "new opportunity form should preselect the company");
    check((await app.inputValue("#opp-stage")) !== "", "new opportunity form should default to the first open stage");
    await app.fill("#opp-name", "E2E Platform Rollout");
    await app.selectOption("#opp-stage", { label: "Qualified" });
    await app.selectOption("#opp-contact", { label: "Nadia Hassan" });
    await app.fill("#opp-amount", "42,000");
    const expectedCloseDate = isoDate(40);
    await app.fill("#opp-close-date", expectedCloseDate);
    await app.fill("#opp-description", "Pilot expansion covering three regions.");
    check(await app.locator('label[for="cf-renewal_risk"]').isVisible(), "custom field should render on the opportunity form");
    await app.selectOption("#cf-renewal_risk", { label: "High" });
    await pathIs(app, /^\/opportunities\/[0-9a-f-]{36}$/, () => app.getByRole("button", { name: /Create opportunity/ }).click());
    await waitFlash(app, "Opportunity created.");
    const opportunityID = idFromURL(app);
    check(await app.locator("h1").filter({ hasText: "E2E Platform Rollout" }).isVisible(), "opportunity detail should show new deal");
    check((await app.locator(".metric-amount").innerText()).includes("$42,000"), "opportunity amount should render as $42,000");
    check((await app.locator(".record-metric .status-pill").innerText()).includes("Qualified"), "new opportunity should be in Qualified");
    check((await app.locator(".property").filter({ hasText: "Renewal risk" }).first().innerText()).includes("High"), "custom field value should render in the opportunity overview");

    // Add note
    const noteText = "Nadia confirmed the pilot budget is approved. Security review starts Monday.";
    await app.fill("#opp-note", noteText);
    await app.getByRole("button", { name: /Add note/ }).click();
    await waitFlash(app, "Note added.");
    check(await app.getByText(noteText).isVisible(), "new note should appear on the opportunity");

    // Move stage from the record page
    await app.selectOption("#stage-move", { label: "Proposal" });
    await app.getByRole("button", { name: "Update stage" }).click();
    await waitFlash(app, "Stage updated.");
    check((await app.locator(".record-metric .status-pill").innerText()).includes("Proposal"), "stage move should update the badge");
    check(await app.getByText("moved opportunity E2E Platform Rollout from Qualified to Proposal").isVisible(), "stage move should be logged in activity");

    // Calendar view places the newly created deal on its close date.
    const closeParts = expectedCloseDate.split("-");
    const closeMonth = `${closeParts[0]}-${closeParts[1]}`;
    await app.goto(`${BASE_URL}/opportunities?view=calendar&month=${closeMonth}`);
    await app.locator(".calendar-card").waitFor();
    check((await app.locator(".calendar-deal").filter({ hasText: "E2E Platform Rollout" }).count()) === 1, "calendar should place the new opportunity on its close date");
    notes.push("company, person, opportunity, custom field, note, stage move, and calendar placement verified");

    // Kanban drag and drop: Proposal -> Negotiation
    await app.goto(`${BASE_URL}/opportunities?view=board`);
    const card = app.locator(".deal-card").filter({ hasText: "E2E Platform Rollout" });
    await card.waitFor();
    const targetColumn = app.locator(".board-col").filter({ has: app.getByRole("heading", { name: "Negotiation", exact: true }) });
    await card.dragTo(targetColumn.locator(".board-drop"));
    await app.locator("#notice-region .notice").filter({ hasText: "Moved “E2E Platform Rollout” to Negotiation." }).waitFor();
    await app.reload();
    await app.locator(".board-col").first().waitFor();
    const movedColumn = app.locator(".board-col").filter({ has: app.getByRole("heading", { name: "Negotiation", exact: true }) });
    check((await movedColumn.locator(".deal-card").filter({ hasText: "E2E Platform Rollout" }).count()) === 1, "drag-and-drop should persist the card in Negotiation");
    check((await movedColumn.locator("[data-count]").innerText()) === "1", "column count should update after drag-and-drop");
    notes.push("Kanban drag-and-drop moved a deal and persisted after reload");

    // Enable won-kickoff extension, close the deal, and wait for the outbox dispatcher to add the note.
    await app.goto(`${BASE_URL}/settings`);
    const kickoffSetting = app.locator(".extension-settings-item").filter({ hasText: "Won kickoff note" });
    check(!(await kickoffSetting.locator('input[type="checkbox"]').isChecked()), "won-kickoff extension should be disabled by default");
    await kickoffSetting.locator('input[type="checkbox"]').click();
    await waitFlash(app, "Extension enabled.");
    check(await app.locator(".extension-settings-item").filter({ hasText: "Won kickoff note" }).locator('input[type="checkbox"]').isChecked(), "won-kickoff toggle should switch on");
    await app.goto(`${BASE_URL}/opportunities/${opportunityID}`);
    await app.selectOption("#stage-move", { label: "Closed Won" });
    await app.getByRole("button", { name: "Update stage" }).click();
    await waitFlash(app, "Stage updated.");
    check((await app.locator(".record-metric .status-pill").innerText()).includes("Closed Won"), "opportunity should move to Closed Won");
    let kickoffNoteVisible = false;
    for (let attempt = 0; attempt < 12; attempt += 1) {
      await app.waitForTimeout(800);
      await app.reload();
      if (await app.getByText("Kickoff checklist:").first().isVisible().catch(() => false)) {
        kickoffNoteVisible = true;
        break;
      }
    }
    check(kickoffNoteVisible, "won-kickoff extension should add a kickoff checklist note after the outbox dispatcher runs");
    notes.push("won-kickoff extension added its note through the durable outbox dispatcher");

    // Opportunity table view and search
    await app.goto(`${BASE_URL}/opportunities?view=table&search=E2E`);
    await app.locator("table.data-table").waitFor();
    check((await app.locator("tbody tr").count()) === 1, "opportunity search should find the one E2E deal");
    await app.goto(`${BASE_URL}/companies?search=e2e`);
    check(await app.getByRole("link", { name: /E2E Labs Updated/ }).first().isVisible(), "company search should be case-insensitive");
    await app.goto(`${BASE_URL}/companies?search=no-such-account-zz`);
    check(await app.getByRole("heading", { name: /No companies match/ }).isVisible(), "empty company search should show an empty state");

    // CSV export dropdown and export download.
    await app.goto(`${BASE_URL}/companies`);
    await app.locator('.page-actions .dropdown [role="button"]').click();
    check(await app.locator(".dropdown-content a").filter({ hasText: "Import from CSV" }).isVisible(), "CSV dropdown should open and show import/export actions");
    const companyExport = await app.request.get(`${BASE_URL}/companies/export.csv?search=E2E`);
    check(companyExport.status() === 200, `company export returned ${companyExport.status()}`);
    const companyCSV = await companyExport.text();
    check(companyCSV.startsWith("name,domain,industry,employees,city,country,description"), "company export should start with the CSV header");
    check(companyCSV.includes("E2E Labs Updated,e2elabs.test,Software,25,Berlin,Germany"), "company export should include the E2E account");

    // CSV import: upload two companies through the daisyUI file input.
    await app.goto(`${BASE_URL}/companies/import`);
    await app.locator(".import-drop").waitFor();
    check(await app.getByText("Expected columns").isVisible(), "import page should explain expected columns");
    if (SCREENSHOT_DIR) {
      await app.waitForTimeout(300);
      await app.screenshot({ path: path.join(SCREENSHOT_DIR, "import.png"), fullPage: false });
    }
    const importCSV = [
      "name,domain,industry,employees,city,country,description",
      "Imported Co One,imported-one.test,Software,15,Berlin,Germany,Imported through the browser workflow",
      "Imported Co Two,imported-two.test,Consulting,8,Lisbon,Portugal,Second imported row",
    ].join("\n");
    await app.setInputFiles("#csv-file", { name: "companies.csv", mimeType: "text/csv", buffer: Buffer.from(importCSV) });
    await pathIs(app, /^\/companies$/, () => app.getByRole("button", { name: /Import companies/ }).click());
    await waitFlash(app, "Imported 2 companies.");
    check(await app.getByRole("link", { name: /Imported Co One/ }).first().isVisible(), "first imported company should appear in the list");
    check(await app.getByRole("link", { name: /Imported Co Two/ }).first().isVisible(), "second imported company should appear in the list");
    const importedExport = await app.request.get(`${BASE_URL}/companies/export.csv?search=Imported`);
    const importedCSV = await importedExport.text();
    check(importedCSV.includes("Imported Co One,imported-one.test,Software,15,Berlin,Germany") && importedCSV.includes("Imported Co Two"), "imported rows should be exportable");
    notes.push("CSV dropdown, company export, and two-row company import verified in the browser");

    // Tasks: create, complete, reopen, delete
    await app.goto(`${BASE_URL}/tasks`);
    await app.fill("#task-title", "E2E follow up on security review");
    await app.fill("#task-description", "Ask Nadia for the completed vendor questionnaire.");
    await app.fill("#task-due", isoDate(2));
    await app.selectOption("#task-related", { label: "E2E Platform Rollout" });
    await pathIs(app, /^\/tasks$/, () => app.getByRole("button", { name: /Add task/ }).click());
    await waitFlash(app, "Task created.");
    let taskRow = app.locator(".task-item").filter({ hasText: "E2E follow up on security review" });
    await taskRow.waitFor();
    await pathIs(app, /^\/tasks$/, () => taskRow.locator('button[title="Mark complete"]').click());
    await waitFlash(app, "Task completed.");
    await app.goto(`${BASE_URL}/tasks?status=done`);
    taskRow = app.locator(".task-item").filter({ hasText: "E2E follow up on security review" });
    await taskRow.waitFor();
    check((await taskRow.getAttribute("class")).includes("is-done"), "completed task should be marked done");
    // Reopen
    await pathIs(app, /^\/tasks$/, () => taskRow.locator('button[title="Reopen task"]').click());
    await waitFlash(app, "Task reopened.");
    await app.goto(`${BASE_URL}/tasks`);
    taskRow = app.locator(".task-item").filter({ hasText: "E2E follow up on security review" });
    await taskRow.waitFor();
    // Delete
    app.once("dialog", (dialog) => dialog.accept());
    await pathIs(app, /^\/tasks$/, () => taskRow.locator('button[title="Delete task"]').click());
    await waitFlash(app, "Task deleted.");
    check((await app.locator(".task-item").filter({ hasText: "E2E follow up on security review" }).count()) === 0, "deleted task should be removed from the list");
    notes.push("task create, complete, reopen, and delete verified");

    // Settings: rename workspace, add stage
    await app.goto(`${BASE_URL}/settings`);
    await app.fill("#settings-workspace", "E2E Workspace Updated");
    await pathIs(app, /^\/settings$/, () => app.getByRole("button", { name: /Save changes/ }).click());
    await waitFlash(app, "Workspace updated.");
    check((await app.locator(".workspace-name").innerText()).includes("E2E Workspace Updated"), "sidebar should show renamed workspace");
    await app.fill("#stage-name", "Technical validation");
    await app.selectOption("#stage-color", "teal");
    await pathIs(app, /^\/settings$/, () => app.getByRole("button", { name: /Add stage/ }).click());
    await waitFlash(app, "Pipeline stage added.");
    check((await app.locator(".stage-settings-name").allInnerTexts()).includes("Technical validation"), "new stage should appear in settings");
    await app.goto(`${BASE_URL}/opportunities/new`);
    check((await app.locator("#opp-stage option").allInnerTexts()).includes("Technical validation"), "new stage should be selectable on opportunity forms");
    notes.push("workspace rename and custom pipeline stage verified");

    // Archive company (people/opportunities remain in workspace)
    await app.goto(`${BASE_URL}/companies/${companyID}`);
    app.once("dialog", (dialog) => dialog.accept());
    await pathIs(app, /^\/companies$/, () => app.locator(".record-actions button", { hasText: "Archive" }).click());
    await waitFlash(app, "Company archived.");
    check((await app.locator("table").getByText("E2E Labs Updated").count()) === 0, "archived company should leave the active list");
    // Archived company detail should now be 404 for its own workspace too.
    const archivedResponse = await app.goto(`${BASE_URL}/companies/${companyID}`);
    check(archivedResponse.status() === 404, "archived company should return 404");
    notes.push("company archive and active-list removal verified");

    // Logout and session protection
    await app.goto(`${BASE_URL}/dashboard`);
    await app.locator('form[action="/logout"] button[type=submit]').click();
    await app.waitForURL((url) => url.pathname === "/login");
    await waitFlash(app, "You have been signed out.");
    await app.goto(`${BASE_URL}/dashboard`);
    await app.waitForURL((url) => url.pathname === "/login");
    notes.push("logout cleared the session and /dashboard redirected to /login");

    /* ------------------------------------------------------------------ */
    /* Cross-workspace isolation in the browser                            */
    /* ------------------------------------------------------------------ */
    const demoPage = await demo.newPage();
    const isolated = await demoPage.goto(`${BASE_URL}/people/${personID}`);
    check(isolated.status() === 404, `other workspace person should be 404, got ${isolated.status()}`);
    check(await demoPage.getByRole("heading", { name: "Page not found" }).isVisible(), "cross-workspace access should render the not-found page");
    const isolatedOpportunity = await demoPage.goto(`${BASE_URL}/opportunities/${opportunityID}`);
    check(isolatedOpportunity.status() === 404, `other workspace opportunity should be 404, got ${isolatedOpportunity.status()}`);
    await demoPage.close();
    notes.push("cross-workspace record URLs returned 404");

    /* ------------------------------------------------------------------ */
    /* Mobile responsive spot checks                                       */
    /* ------------------------------------------------------------------ */
    const mobile = await browser.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 1 });
    const m = await mobile.newPage();
    await login(m, "demo@manja.app", "manja-demo");
    await m.locator("h1").filter({ hasText: "Jordan" }).waitFor();
    await assertNoPageOverflow(m, "mobile dashboard", layoutFailures);
    await m.locator("[data-sidebar-toggle]").click();
    await m.locator("#sidebar.open").waitFor();
    if (SCREENSHOT_DIR) {
      await m.waitForTimeout(350); // let the slide-in transition finish before capturing
      await m.screenshot({ path: path.join(SCREENSHOT_DIR, "mobile-dashboard.png"), fullPage: false });
    }
    await m.locator(".sidebar-scrim").click({ position: { x: 360, y: 400 } });
    check(!(await m.locator("#sidebar").getAttribute("class")).includes("open"), "mobile sidebar should close from the scrim");
    await m.goto(`${BASE_URL}/opportunities`);
    await m.locator(".board-col").first().waitFor();
    await assertNoPageOverflow(m, "mobile opportunity board", layoutFailures);
    await m.goto(`${BASE_URL}/tasks`);
    await m.locator(".task-list").waitFor();
    await assertNoPageOverflow(m, "mobile tasks", layoutFailures);
    await m.goto(`${BASE_URL}/settings`);
    await m.locator(".stage-settings-item").first().waitFor();
    await assertNoPageOverflow(m, "mobile settings", layoutFailures);
    await mobile.close();
    notes.push("mobile sidebar and 390px layout checks passed");

    await owner.close();

    check(layoutFailures.length === 0, `layout failures:\n${layoutFailures.join("\n")}`);
    check(errors.length === 0, `browser errors:\n${errors.join("\n")}`);

    console.log("PASS: Manja CRM browser workflow");
    notes.forEach((note) => console.log(`  ✓ ${note}`));
    console.log(`  ✓ no console errors, no page errors, no horizontal overflow at tested sizes`);
  } finally {
    if (demoContext) await demoContext.close().catch(() => {});
    await browser.close().catch(() => {});
  }
}

main().catch((error) => {
  console.error("FAIL:", error.message);
  process.exit(1);
});
