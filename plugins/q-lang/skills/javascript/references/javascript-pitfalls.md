Checked in Chromium and with Node 22.24.0, 24.24.0 and 26.15.1 on Linux, 2026-12-24.

# JavaScript: ten faults with Bad / Good pairs

A code such as `JS-CORE-02` names a rule of the pack: `q code rules javascript --code JS-CORE-02` prints it. "Found by" names the lint rule or the scan pattern that reports the fault; `read` means that only a reader finds it. Every Bad block passes `node --check`. A project rule wins over this file.

## Contents

1 text to number · 2 listener per redraw · 3 click on a row · 4 Enter and IME · 5 form in a click handler · 6 search race · 7 SIGTERM · 8 text from the environment · 9 write in place · 10 saved state

## Pairs

### 1. `JS-CORE-02`: `parseInt` accepts "12abc"

```js
// Bad: gives 12 for "12abc", and `Number("")` would give 0
export const quantity = (text) => parseInt(text, 10);
```

```js
// Good
export function quantity(text) {
  const value = /^\d+$/.test(text) ? Number(text) : NaN;
  if (!Number.isSafeInteger(value)) throw new RangeError(`not a whole number: ${text}`);
  return value;
}
```

The same check fits a port or a limit from the environment. Found by: read.

### 2. `JS-DOM-03`: each redraw adds a listener

```js
// Bad: after three redraws one click opens the order three times
export function drawRows(list, orders, open) {
  list.replaceChildren(...orders.map((o) => Object.assign(document.createElement("li"), { textContent: o.id })));
  list.addEventListener("click", (event) => open(event.target.textContent));
}
```

```js
// Good
export function listenOnce(list, open) {
  list.addEventListener("click", (event) => {
    const row = event.target.closest("li");
    if (row) open(row.textContent);
  });
}

export function drawRows(list, orders) {
  list.replaceChildren(...orders.map((o) => Object.assign(document.createElement("li"), { textContent: o.id })));
}
```

`listenOnce` runs one time, when the page starts. `closest` also finds the row when the click lands on something inside it. Found by: read.

### 3. `JS-DOM-04`: a row that only the mouse can open

```js
// Bad: Tab does not stop at the row, Enter does nothing
export function addRow(body, order, open) {
  const row = body.insertRow();
  row.insertCell().textContent = order.id;
  row.addEventListener("click", () => open(order.id));
}
```

```js
// Good
export function addRow(body, order, open) {
  const button = Object.assign(document.createElement("button"), { type: "button", textContent: order.id });
  button.addEventListener("click", () => open(order.id));
  body.insertRow().insertCell().append(button);
}
```

A `tabindex` and a key handler on the row are more code and still have no role. Found by: read.

### 4. `JS-DOM-05`: Enter sends while the user is still typing Japanese

```js
// Bad: the Enter that confirms 直火鍋 sends the half-written text
export function sendOnEnter(box, send) {
  box.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && !event.shiftKey) send(box.value);
  });
}
```

```js
// Good
export function sendOnEnter(box, send) {
  box.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || event.shiftKey || event.isComposing || event.keyCode === 229) return;
    event.preventDefault();
    send(box.value);
  });
}
```

Safari sends that Enter with `isComposing` false and `keyCode` 229, so both checks are needed. Found by: scan `enter-no-ime`.

### 5. `JS-DOM-06`: the page leaves before the order is saved

```js
// Bad: `preventDefault()` comes after the `await`: the browser has already sent the form
export function onOrder(form, save) {
  form.querySelector("button").addEventListener("click", async (event) => {
    await save(new FormData(form));
    event.preventDefault();
  });
}
```

```js
// Good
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
```

`submit` also fires for Enter in a field and after the checks of the browser. Found by: read.

### 6. `JS-NET-02`: a late answer to an old search

```js
// Bad: the answer to "po" can come after the answer to "pot" and replaces it
export async function search(text, show) {
  const response = await fetch(`/api/items?${new URLSearchParams({ q: text })}`);
  show(await response.json());
}
```

```js
// Good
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
```

A delay (debounce) makes it rarer and does not remove it. Found by: read.

### 7. `JS-NODE-03`: a restart cuts running requests

```js
// Bad: SIGTERM ends the process at once; the client gets no answer
export function serve(handler, port) {
  return createServer(handler).listen(port);
}
```

```js
// Good
export function serve(handler, port, limit = 10_000) {
  const server = createServer(handler).listen(port);
  process.once("SIGTERM", () => {
    server.close(() => process.exit(0));
    setTimeout(() => process.exit(1), limit).unref();
  });
  return server;
}
```

It uses `createServer` of `node:http`. Close the database after `server.close()` calls back. As process 1 in a container, Node without this handler ignores SIGTERM until it is killed. Found by: read.

### 8. `JS-NODE-04`: `MAIL_ENABLED=false` sends mail

```js
// Bad: `"false"` is a text with letters, so it is true
export function openMail(mail) {
  if (process.env.MAIL_ENABLED) mail.open();
}
```

```js
// Good
function flag(name) {
  const text = process.env[name] ?? "false";
  if (text !== "true" && text !== "false") throw new Error(`${name} must be true or false, not "${text}"`);
  return text === "true";
}
export const readConfig = () => ({ mail: flag("MAIL_ENABLED") });
```

Read all values at the start, so that a wrong one stops the start and not a request at night. Found by: scan `env-flag`.

### 9. `JS-NODE-07`: a reader sees half a file

```js
// Bad: `writeFile` empties the file first; a reader in that moment gets broken JSON
export function savePrices(prices, done) {
  writeFile("prices.json", JSON.stringify(prices), done);
}
```

```js
// Good
export async function savePrices(prices) {
  const part = `prices.json.${randomUUID()}.tmp`;
  try {
    await writeFile(part, JSON.stringify(prices));
    await rename(part, "prices.json");
  } finally {
    await rm(part, { force: true });
  }
}
```

It uses `rename`, `rm`, `writeFile` of `node:fs/promises` and `randomUUID` of `node:crypto`. The temporary file is in the same folder, because `rename` cannot move between disks. Found by: read.

### 10. `JS-STORE-02`: an old value in `localStorage` stops the page

```js
// Bad: broken or blocked storage throws, and the script ends there
export const loadFilter = () => JSON.parse(localStorage.getItem("filter"));
```

```js
// Good
export function loadFilter(defaults = { status: "all" }) {
  try {
    const saved = JSON.parse(localStorage.getItem("filter"));
    return typeof saved?.status === "string" ? { status: saved.status } : defaults;
  } catch {
    return defaults;
  }
}
```

What an older version of the page wrote is outside data too. Found by: read.
