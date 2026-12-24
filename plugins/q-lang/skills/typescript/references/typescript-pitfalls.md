Checked with TypeScript 6.0.2 and 7.1.2, typescript-eslint 8.77.0 and Node 22.24.0 and 24.24.0 on Linux, 2026-12-22.

# TypeScript: ten faults with Bad / Good pairs

A code such as `TS-ASYNC-01` names a rule of the pack: `q code rules typescript --code TS-ASYNC-01` prints it. "Found by" names the lint rule or compiler option that reports the fault; `read` means that only a reader finds it. Every Bad block passes `tsc` with `strict`. A project rule wins over this file.

## Contents

1 `forEach` with `async` · 2 `return` in `try` · 3 awaits one after another · 4 read, `await`, write · 5 `as` on outside data · 6 read by index · 7 spread over defaults · 8 date text without an offset · 9 today in UTC · 10 text cut into chunks

## Pairs

### 1. `TS-ASYNC-01`: `forEach` does not wait for an `async` callback

```ts
// Bad: returns before anything is saved; a failed save becomes an unhandled rejection
export async function saveAll(ids: string[], save: (id: string) => Promise<void>) {
  ids.forEach(async (id) => {
    await save(id);
  });
}
```

```ts
// Good
export async function saveAll(ids: string[], save: (id: string) => Promise<void>) {
  for (const id of ids) {
    await save(id);
  }
}
```

Found by: `no-misused-promises`; for a call with no `await`, `no-floating-promises`.

### 2. `TS-ASYNC-02`: `catch` misses the error of a promise that is returned without `await`

```ts
// Bad: a failed load() rejects to the caller and never gives 0
export async function stockOrZero(load: () => Promise<number>) {
  try {
    return load();
  } catch {
    return 0;
  }
}
```

```ts
// Good
export async function stockOrZero(load: () => Promise<number>) {
  try {
    return await load();
  } catch {
    return 0;
  }
}
```

With `finally`, the clean-up also runs too early. Found by: `return-await`.

### 3. `TS-ASYNC-03`: the second promise fails while the first is still awaited

```ts
// Bad: when stock fails first, Node ends the process with an unhandled rejection
export async function view(loadOrder: () => Promise<string>, loadStock: () => Promise<number>) {
  const order = loadOrder();
  const stock = loadStock();
  return { order: await order, stock: await stock };
}
```

```ts
// Good
export async function view(loadOrder: () => Promise<string>, loadStock: () => Promise<number>) {
  const [order, stock] = await Promise.all([loadOrder(), loadStock()]);
  return { order, stock };
}
```

`Promise.all` does not stop the other call when one fails. Found by: read.

### 4. `TS-ASYNC-04`: `total += await …` writes back an old total

```ts
// Bad: total is read before the wait; two calls at once lose one amount
let total = 0;
export async function reserve(load: () => Promise<number>) {
  total += await load();
  return total;
}
```

```ts
// Good: no await between the read and the write
let total = 0;
export async function reserve(load: () => Promise<number>) {
  const amount = await load();
  total += amount;
  return total;
}
```

Found by: read. ESLint `require-atomic-updates` reports it, with many false alarms.

### 5. `TS-TYPE-01`: `as` on outside data checks nothing

```ts
// Bad: '{"id":1}' passes, and total is undefined far from here
type Invoice = { id: string; total: number };

export function parseInvoice(text: string): Invoice {
  return JSON.parse(text) as Invoice;
}
```

```ts
// Good: the compiler asks for the check, because the value is unknown
type Invoice = { id: string; total: number };

function isInvoice(v: unknown): v is Invoice {
  return typeof v === "object" && v !== null
    && "id" in v && typeof v.id === "string"
    && "total" in v && typeof v.total === "number";
}

export function parseInvoice(text: string): Invoice {
  const value: unknown = JSON.parse(text);
  if (!isInvoice(value)) throw new TypeError("not an invoice");
  return value;
}
```

`fetchJson<T>(url): Promise<T>` hides the same cast. Use the schema library when the project has one. Found by: read.

### 6. `TS-TYPE-02`: `rows[0]` can be `undefined`, and its type does not say so

```ts
// Bad: TypeError on an empty list
export function firstTotal(rows: { total: number }[]) {
  return rows[0].total;
}
```

```ts
// Good
export function firstTotal(rows: { total: number }[]) {
  return rows[0]?.total ?? 0;
}
```

The same holds for `record[key]`. Found by: tsc `noUncheckedIndexedAccess`, which `strict` does not turn on.

### 7. `TS-TYPE-03`: spreading options over defaults copies `undefined` too

```ts
// Bad: an empty form field gives attempts: undefined, and the default 3 is gone
type Retry = { attempts?: number };

export function retry(given: Retry) {
  return { attempts: 3, ...given };
}

export const fromForm = (attempts: number | undefined) => retry({ attempts });
```

```ts
// Good
type Retry = { attempts?: number | undefined };

export function retry(given: Retry) {
  return { attempts: given.attempts ?? 3 };
}

export const fromForm = (attempts: number | undefined) => retry({ attempts });
```

Found by: tsc `exactOptionalPropertyTypes`, which `strict` does not turn on.

### 8. `TS-CORE-01`: a date text without an offset is read in two ways

```ts
// Bad: a day alone is UTC, a day with a time is the zone of the server
export const opensAt = (day: string) => new Date(day);
export const closesAt = (day: string) => new Date(`${day}T18:00`);
```

```ts
// Good: the business zone is stated
export const opensAt = (day: string) => new Date(`${day}T00:00:00+09:00`);
export const closesAt = (day: string) => new Date(`${day}T18:00:00+09:00`);
```

A zone with summer time has no fixed offset: use the date library of the project. Found by: read.

### 9. `TS-CORE-02`: `toISOString()` gives the UTC day, not the day of the user

```ts
// Bad: in Tokyo this is yesterday until 09:00
export function invoiceDay(now = new Date()) {
  return now.toISOString().slice(0, 10);
}
```

```ts
// Good
export function invoiceDay(now = new Date(), timeZone = "Asia/Tokyo") {
  const format = new Intl.DateTimeFormat("en", { timeZone, year: "numeric", month: "2-digit", day: "2-digit" });
  const part = new Map(format.formatToParts(now).map((p) => [p.type, p.value]));
  return `${part.get("year")}-${part.get("month")}-${part.get("day")}`;
}
```

Found by: read. `q code lang-scan` finds the form `new Date().toISOString().slice(0, 10)`.

### 10. `TS-CORE-10`: a character cut between two chunks becomes `U+FFFD`

```ts
// Bad: `${chunk}` and chunk.toString() on a Buffer do the same
export async function readBody(chunks: AsyncIterable<Uint8Array>) {
  let text = "";
  for await (const chunk of chunks) text += new TextDecoder().decode(chunk);
  return text;
}
```

```ts
// Good: one decoder keeps the half character; fatal refuses a wrong encoding
export async function readBody(chunks: AsyncIterable<Uint8Array>) {
  const decoder = new TextDecoder("utf-8", { fatal: true });
  let text = "";
  for await (const chunk of chunks) text += decoder.decode(chunk, { stream: true });
  return text + decoder.decode();
}
```

Without `fatal: true`, bytes in another encoding (a Shift_JIS file read as UTF-8) become `U+FFFD` too, and nothing reports it; with it, `decode` throws. Found by: read.
