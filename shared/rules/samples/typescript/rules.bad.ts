import { exec } from "node:child_process";
import { createReadStream, createWriteStream } from "node:fs";
import * as path from "node:path";
import type { DatabaseSync } from "node:sqlite";
import { createGzip } from "node:zlib";

// TS-CORE-01
// A server in Tokyo closes the order at 09:00, a server in UTC at 00:00.
export function orderClosesAt(day: string): Date {
  return new Date(day);
}

export function deliveryAt(day: string, time: string): Date {
  return new Date(`${day}T${time}`);
}

// TS-CORE-02
// Before 09:00 in Tokyo and 07:00 in Hanoi this is still yesterday.
export function invoiceDay(): string {
  return new Date().toISOString().slice(0, 10);
}

// TS-CORE-03
export function dueDate(issued: Date, months: number): Date {
  const due = new Date(issued);
  due.setMonth(due.getMonth() + months);
  return due;
}

// TS-CORE-04
// 30 February passes: it silently becomes 2 March.
export function isRealDay(day: string): boolean {
  return /^\d{4}-\d{2}-\d{2}$/.test(day) && !Number.isNaN(new Date(day).getTime());
}

// TS-CORE-05
export function invoiceTotal(prices: number[]): number {
  return prices.reduce((sum, price) => sum + price, 0);
}

export function orderIdOf(body: string): string {
  const order: { id: number } = JSON.parse(body);
  return String(order.id);
}

// TS-CORE-06
export function lowestStock(levels: number[]): number | undefined {
  return [...levels].sort()[0];
}

// TS-CORE-07
export function countByTag(tags: string[]): Record<string, number> {
  const counts: Record<string, number> = {};
  for (const tag of tags) {
    counts[tag] = (counts[tag] ?? 0) + 1;
  }
  return counts;
}

export type Settings = { [key: string]: unknown };
export function mergeSettings(target: Settings, extra: Settings): Settings {
  for (const key in extra) {
    const value = extra[key];
    if (value !== null && typeof value === "object") {
      target[key] = mergeSettings((target[key] ?? {}) as Settings, value as Settings);
    } else {
      target[key] = value;
    }
  }
  return target;
}

// TS-CORE-08
// The column holds 20 bytes; the label on the screen holds 5 characters.
export function fitsColumn(name: string): boolean {
  return name.length <= 20;
}

export function shortLabel(name: string): string {
  return name.slice(0, 5);
}

// TS-CORE-09
export function hasCustomer(names: string[], wanted: string): boolean {
  return names.includes(wanted);
}

// TS-CORE-10
export function readCsv(bytes: Uint8Array): string {
  return Buffer.from(bytes).toString("utf8");
}

export async function readBody(chunks: AsyncIterable<Uint8Array>): Promise<string> {
  let text = "";
  for await (const chunk of chunks) {
    text += new TextDecoder().decode(chunk);
  }
  return text;
}

// TS-CORE-11
const TICKET = /^T-\d+$/g;
export function onlyTickets(codes: string[]): string[] {
  return codes.filter((code) => TICKET.test(code));
}

// TS-CORE-12
export function fillTemplate(template: string, note: string): string {
  return template.replace("{note}", note);
}

// TS-CORE-13
export function listArchive(file: string, done: (out: string) => void): void {
  exec(`tar -tf ${file}`, (_error, stdout) => done(stdout));
}

// TS-CORE-14
export function findOrders(db: DatabaseSync, buyer: string, sort: string): unknown[] {
  return db.prepare(`SELECT id FROM orders WHERE buyer = '${buyer}' ORDER BY ${sort}`).all();
}

// TS-CORE-15
export function attachmentPath(base: string, name: string): string {
  return path.join(base, name);
}

// TS-ASYNC-01
export function saveAll(ids: string[], save: (id: string) => Promise<void>): void {
  ids.forEach(async (id) => {
    await save(id);
  });
}

export function closeOrder(id: string, save: (id: string) => Promise<void>): string {
  save(id);
  return "closed";
}

// TS-ASYNC-02
export async function stockOrZero(load: () => Promise<number>): Promise<number> {
  try {
    return load();
  } catch {
    return 0;
  }
}

// TS-ASYNC-03
export async function orderView(loadOrder: () => Promise<string>, loadStock: () => Promise<number>) {
  const order = loadOrder();
  const stock = loadStock();
  return { order: await order, stock: await stock };
}

// TS-ASYNC-04
let reserved = 0;
export async function reserve(load: () => Promise<number>): Promise<number> {
  reserved += await load();
  return reserved;
}

// TS-ASYNC-05
export async function loadPrice(url: string): Promise<string> {
  const late = new Promise<never>((_resolve, reject) => {
    setTimeout(() => reject(new Error("price service is slow")), 100);
  });
  const response = await Promise.race([fetch(url), late]);
  return response.text();
}

// TS-ASYNC-06
export function compress(from: string, to: string): Promise<void> {
  return new Promise((resolve, reject) => {
    const out = createReadStream(from).pipe(createGzip()).pipe(createWriteStream(to));
    out.on("finish", resolve);
    out.on("error", reject);
  });
}

// TS-TYPE-01
export type Invoice = { id: string; total: number };
export function parseInvoice(text: string): Invoice {
  return JSON.parse(text) as Invoice;
}

export function parseJson<T>(text: string): T {
  return JSON.parse(text);
}

// TS-TYPE-02
export function firstTotal(rows: { total: number }[]): number {
  const first = rows[0];
  return first.total;
}

// TS-TYPE-03
export type Retry = { attempts?: number; delayMs?: number };
export function retryOptions(given: Retry): Retry {
  return { attempts: 3, delayMs: 200, ...given };
}

export function fromForm(attempts: number | undefined): Retry {
  return retryOptions({ attempts });
}
