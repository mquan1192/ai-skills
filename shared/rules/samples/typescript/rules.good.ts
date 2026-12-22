import { execFile } from "node:child_process";
import { createReadStream, createWriteStream } from "node:fs";
import * as path from "node:path";
import type { DatabaseSync } from "node:sqlite";
import { pipeline } from "node:stream/promises";
import { createGzip } from "node:zlib";

// TS-CORE-01
// The order closes at 00:00 in Tokyo on every server.
export function orderClosesAt(day: string): Date {
  return new Date(`${day}T00:00:00+09:00`);
}

export function deliveryAt(day: string, time: string): Date {
  return new Date(`${day}T${time}+09:00`);
}

// TS-CORE-02
export function invoiceDay(timeZone = "Asia/Tokyo"): string {
  const format = new Intl.DateTimeFormat("en", { timeZone, year: "numeric", month: "2-digit", day: "2-digit" });
  const parts = new Map(format.formatToParts(new Date()).map((p) => [p.type, p.value]));
  return `${parts.get("year")}-${parts.get("month")}-${parts.get("day")}`;
}

// TS-CORE-03
export function dueDate(issued: Date, months: number): Date {
  const due = new Date(issued);
  const day = due.getDate();
  due.setDate(1);
  due.setMonth(due.getMonth() + months);
  const lastDay = new Date(due.getFullYear(), due.getMonth() + 1, 0).getDate();
  due.setDate(Math.min(day, lastDay));
  return due;
}

// TS-CORE-04
export function isRealDay(day: string): boolean {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(day)) return false;
  const date = new Date(`${day}T00:00:00Z`);
  return !Number.isNaN(date.getTime()) && date.toISOString().startsWith(day);
}

// TS-CORE-05
export function invoiceTotal(pricesInCents: number[]): number {
  return pricesInCents.reduce((sum, price) => sum + price, 0);
}

export function orderIdOf(body: string): string {
  const order: { id: unknown } = JSON.parse(body);
  if (typeof order.id !== "string") throw new TypeError("order id must be a string");
  return order.id;
}

// TS-CORE-06
export function lowestStock(levels: number[]): number | undefined {
  return [...levels].sort((a, b) => a - b)[0];
}

// TS-CORE-07
export function countByTag(tags: string[]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const tag of tags) {
    counts.set(tag, (counts.get(tag) ?? 0) + 1);
  }
  return counts;
}

export type Settings = { [key: string]: unknown };
const UNSAFE_KEYS = new Set(["__proto__", "constructor", "prototype"]);
export function mergeSettings(target: Settings, extra: Settings): Settings {
  for (const [key, value] of Object.entries(extra)) {
    if (UNSAFE_KEYS.has(key)) continue;
    if (value !== null && typeof value === "object") {
      const own = Object.hasOwn(target, key) ? target[key] : undefined;
      target[key] = mergeSettings((own ?? {}) as Settings, value as Settings);
    } else {
      target[key] = value;
    }
  }
  return target;
}

// TS-CORE-08
export function fitsColumn(name: string): boolean {
  return new TextEncoder().encode(name).length <= 20;
}

export function shortLabel(name: string): string {
  const characters = new Intl.Segmenter("ja", { granularity: "grapheme" }).segment(name);
  return Array.from(characters, (part) => part.segment).slice(0, 5).join("");
}

// TS-CORE-09
export function hasCustomer(names: string[], wanted: string): boolean {
  const key = wanted.normalize("NFC");
  return names.some((name) => name.normalize("NFC") === key);
}

// TS-CORE-10
export function readCsv(bytes: Uint8Array): string {
  return new TextDecoder("shift_jis", { fatal: true }).decode(bytes);
}

export async function readBody(chunks: AsyncIterable<Uint8Array>): Promise<string> {
  const decoder = new TextDecoder("utf-8", { fatal: true });
  let text = "";
  for await (const chunk of chunks) {
    text += decoder.decode(chunk, { stream: true });
  }
  return text + decoder.decode();
}

// TS-CORE-11
const TICKET = /^T-\d+$/;
export function onlyTickets(codes: string[]): string[] {
  return codes.filter((code) => TICKET.test(code));
}

// TS-CORE-12
export function fillTemplate(template: string, note: string): string {
  return template.replace("{note}", () => note);
}

// TS-CORE-13
export function listArchive(file: string, done: (out: string) => void): void {
  execFile("tar", ["-t", "-f", path.resolve(file)], (_error, stdout) => done(stdout));
}

// TS-CORE-14
const SORT_COLUMNS = new Map([["id", "id"], ["newest", "created_at DESC"]]);
export function findOrders(db: DatabaseSync, buyer: string, sort: string): unknown[] {
  const orderBy = SORT_COLUMNS.get(sort) ?? "id";
  return db.prepare(`SELECT id FROM orders WHERE buyer = ? ORDER BY ${orderBy}`).all(buyer);
}

// TS-CORE-15
export function attachmentPath(base: string, name: string): string {
  // Nobody can make links in this folder; otherwise compare what fs.realpath returns.
  const root = path.resolve(base);
  const full = path.resolve(root, name);
  if (!full.startsWith(root + path.sep)) throw new RangeError("path leaves the attachment folder");
  return full;
}

// TS-ASYNC-01
export async function saveAll(ids: string[], save: (id: string) => Promise<void>): Promise<void> {
  for (const id of ids) {
    await save(id);
  }
}

export async function closeOrder(id: string, save: (id: string) => Promise<void>): Promise<string> {
  await save(id);
  return "closed";
}

// TS-ASYNC-02
export async function stockOrZero(load: () => Promise<number>): Promise<number> {
  try {
    return await load();
  } catch {
    return 0;
  }
}

// TS-ASYNC-03
export async function orderView(loadOrder: () => Promise<string>, loadStock: () => Promise<number>) {
  const [order, stock] = await Promise.all([loadOrder(), loadStock()]);
  return { order, stock };
}

// TS-ASYNC-04
let reserved = 0;
export async function reserve(load: () => Promise<number>): Promise<number> {
  const amount = await load();
  reserved += amount;
  return reserved;
}

// TS-ASYNC-05
export async function loadPrice(url: string): Promise<string> {
  const response = await fetch(url, { signal: AbortSignal.timeout(100) });
  return response.text();
}

// TS-ASYNC-06
export async function compress(from: string, to: string): Promise<void> {
  await pipeline(createReadStream(from), createGzip(), createWriteStream(to));
}

// TS-TYPE-01
export type Invoice = { id: string; total: number };
function isInvoice(value: unknown): value is Invoice {
  return typeof value === "object" && value !== null
    && "id" in value && typeof value.id === "string"
    && "total" in value && typeof value.total === "number";
}

export function parseInvoice(text: string): Invoice {
  const value: unknown = JSON.parse(text);
  if (!isInvoice(value)) throw new TypeError("not an invoice");
  return value;
}

export function parseJson(text: string): unknown {
  return JSON.parse(text);
}

// TS-TYPE-02
export function firstTotal(rows: { total: number }[]): number {
  const first = rows[0];
  return first === undefined ? 0 : first.total;
}

// TS-TYPE-03
export type Retry = { attempts?: number | undefined; delayMs?: number | undefined };
export function retryOptions(given: Retry): Retry {
  return { attempts: given.attempts ?? 3, delayMs: given.delayMs ?? 200 };
}

export function fromForm(attempts: number | undefined): Retry {
  return retryOptions({ attempts });
}
