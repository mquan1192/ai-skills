import { readFileSync, writeFile } from "node:fs";
import { createServer } from "node:http";

// JS-CORE-01
export const pageSize = (given) => given || 20;

// JS-CORE-02
export const quantity = (text) => parseInt(text, 10);

// JS-CORE-03
export async function charge(pay) {
  try {
    return await pay();
  } catch (error) {
    console.error(error);
    return null;
  }
}

export async function refund(pay) {
  try {
    return await pay();
  } catch (error) {
    throw new Error("the refund did not go through");
  }
}

// JS-DOM-01
export function showNote(box, note) {
  box.innerHTML = `<p>${note}</p>`;
}

// JS-DOM-02
export function setWebsite(link, url) {
  link.href = url;
}

// JS-DOM-03
export function drawRows(list, orders, open) {
  list.replaceChildren(...orders.map((o) => Object.assign(document.createElement("li"), { textContent: o.id })));
  list.addEventListener("click", (event) => open(event.target.textContent));
}

// JS-DOM-04
export function addRow(body, order, open) {
  const row = body.insertRow();
  row.insertCell().textContent = order.id;
  row.addEventListener("click", () => open(order.id));
}

// JS-DOM-05
export function sendOnEnter(box, send) {
  box.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && !event.shiftKey) send(box.value);
  });
}

// JS-DOM-06
export function onOrder(form, save) {
  form.querySelector("button").addEventListener("click", async (event) => {
    await save(new FormData(form));
    event.preventDefault();
  });
}

// JS-DOM-07
export function onPaid(done) {
  addEventListener("message", (event) => done(event.data));
  parent.postMessage({ ready: true }, "*");
}

// JS-MOD-01
export const here = () => __dirname;

// JS-MOD-02
export const loadMoney = () => import("./money");

// JS-MOD-03
export const authorization = () => `Bearer ${import.meta.env.VITE_ADMIN_KEY}`;

// JS-NET-01
export async function loadOrder(id) {
  const response = await fetch(`/api/orders/${encodeURIComponent(id)}`);
  return response.json();
}

// JS-NET-02
export async function search(text, show) {
  const response = await fetch(`/api/items?${new URLSearchParams({ q: text })}`);
  show(await response.json());
}

// JS-NET-03
export const searchUrl = (text) => `/api/items?q=${text}`;

// JS-NODE-01
export function guard() {
  process.on("uncaughtException", (error) => console.error(error));
}

// JS-NODE-02
export function copyTo(from, to) {
  from.pipe(to);
}

// JS-NODE-03
export function serve(handler, port) {
  return createServer(handler).listen(port);
}

// JS-NODE-04
export function openMail(mail) {
  if (process.env.MAIL_ENABLED) mail.open();
}

// JS-NODE-05
export function sendTerms(request, response) {
  response.end(readFileSync("terms.html"));
}

// JS-NODE-06
export function printAll(rows) {
  process.stdout.write(JSON.stringify(rows));
  process.exit(0);
}

// JS-NODE-07
export function savePrices(prices, done) {
  writeFile("prices.json", JSON.stringify(prices), done);
}

// JS-NODE-08
export function newLink() {
  const resetToken = Math.random().toString(36).slice(2);
  return resetToken;
}

// JS-STORE-01
export function signedIn(answer) {
  localStorage.setItem("token", answer.token);
}

// JS-STORE-02
export const loadFilter = () => JSON.parse(localStorage.getItem("filter"));
