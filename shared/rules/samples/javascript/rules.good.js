import { randomBytes, randomUUID } from "node:crypto";
import { rename, rm, writeFile } from "node:fs/promises";
import { createServer } from "node:http";
import { createReadStream } from "node:fs";
import { pipeline } from "node:stream/promises";

// JS-CORE-01
export const pageSize = (given) => given ?? 20;

// JS-CORE-02
export function quantity(text) {
  const value = /^\d+$/.test(text) ? Number(text) : NaN;
  if (!Number.isSafeInteger(value)) throw new RangeError(`not a whole number: ${text}`);
  return value;
}

// JS-CORE-03
export async function charge(pay) {
  try {
    return await pay();
  } catch (error) {
    throw new Error("the payment did not go through", { cause: error });
  }
}

// JS-DOM-01
export function showNote(box, note) {
  const text = document.createElement("p");
  text.textContent = note;
  box.replaceChildren(text);
}

// JS-DOM-02
export function setWebsite(link, url) {
  const parsed = URL.parse(url);
  if (parsed && ["http:", "https:"].includes(parsed.protocol)) link.href = parsed.href;
  else link.removeAttribute("href");
}

// JS-DOM-03
export function listenOnce(list, open) {
  list.addEventListener("click", (event) => {
    const row = event.target.closest("li");
    if (row) open(row.textContent);
  });
}

export function drawRows(list, orders) {
  list.replaceChildren(...orders.map((o) => Object.assign(document.createElement("li"), { textContent: o.id })));
}

// JS-DOM-04
export function addRow(body, order, open) {
  const button = Object.assign(document.createElement("button"), { type: "button", textContent: order.id });
  button.addEventListener("click", () => open(order.id));
  body.insertRow().insertCell().append(button);
}

// JS-DOM-05
export function sendOnEnter(box, send) {
  box.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.shiftKey || event.isComposing || event.keyCode === 229) return;
    event.preventDefault();
    send(box.value);
  });
}

// JS-DOM-06
export function onOrder(form, save, showError) {
  let busy = false;
  form.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (busy) return;
    busy = true;
    try {
      await save(new FormData(form));
    } catch (error) {
      showError(error);
    } finally {
      busy = false;
    }
  });
}

// JS-DOM-07
export function onPaid(done, shop = "https://pay.example.com") {
  addEventListener("message", (event) => {
    if (event.origin === shop) done(event.data);
  });
  parent.postMessage({ ready: true }, shop);
}

// JS-MOD-01
export const here = () => import.meta.dirname;

// JS-MOD-02
export const loadMoney = () => import("./money.js");

// JS-MOD-03
export const listOrders = () => fetch("/api/orders", { credentials: "same-origin" });

// JS-NET-01
export async function loadOrder(id) {
  const response = await fetch(`/api/orders/${encodeURIComponent(id)}`);
  if (!response.ok) throw new Error(`order ${id}: HTTP ${response.status}`);
  return response.json();
}

// JS-NET-02
let running;
export async function search(text, show) {
  running?.abort();
  const mine = (running = new AbortController());
  try {
    const response = await fetch(`/api/items?${new URLSearchParams({ q: text })}`, { signal: mine.signal });
    if (!response.ok) throw new Error(`search: HTTP ${response.status}`);
    const items = await response.json();
    if (!mine.signal.aborted) show(items);
  } catch (error) {
    if (!mine.signal.aborted) throw error;
  }
}

// JS-NET-03
export const searchUrl = (text) => `/api/items?${new URLSearchParams({ q: text })}`;

// JS-NODE-01
export function guard() {
  process.on("uncaughtException", (error) => {
    console.error(error);
    process.exit(1);
  });
}

// JS-NODE-02
export const copyTo = (from, to) => pipeline(from, to);

// JS-NODE-03
export function serve(handler, port, limit = 10_000) {
  const server = createServer(handler).listen(port);
  process.once("SIGTERM", () => {
    server.close(() => process.exit(0));
    setTimeout(() => process.exit(1), limit).unref();
  });
  return server;
}

// JS-NODE-04
function flag(name) {
  const text = process.env[name] ?? "false";
  if (text !== "true" && text !== "false") throw new Error(`${name} must be true or false, not "${text}"`);
  return text === "true";
}
export const readConfig = () => ({ mail: flag("MAIL_ENABLED") });

// JS-NODE-05
export const sendTerms = (request, response) => pipeline(createReadStream("terms.html"), response);

// JS-NODE-06
export function printAll(rows) {
  process.stdout.write(JSON.stringify(rows));
  process.exitCode = 0;
}

// JS-NODE-07
export async function savePrices(prices) {
  const part = `prices.json.${randomUUID()}.tmp`;
  try {
    await writeFile(part, JSON.stringify(prices));
    await rename(part, "prices.json");
  } finally {
    await rm(part, { force: true });
  }
}

// JS-NODE-08
export const newLink = () => randomBytes(32).toString("base64url");

// JS-STORE-01
export const me = () => fetch("/api/me", { credentials: "same-origin" });

// JS-STORE-02
export function loadFilter(defaults = { status: "all" }) {
  try {
    const saved = JSON.parse(localStorage.getItem("filter"));
    return typeof saved?.status === "string" ? { status: saved.status } : defaults;
  } catch {
    return defaults;
  }
}
