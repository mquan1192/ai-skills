type Db = { query<T>(sql: string, values?: unknown[]): Promise<T[]> };
declare function sql(parts: TemplateStringsArray, ...values: unknown[]): Promise<unknown[]>;

const TABLE = "orders";
const MAX_AGE = 30;

// A comment that says db.query(`SELECT id FROM orders WHERE id = ${id}`) is not a finding.
export const HELP = "never put ${id} into a query( ) that says SELECT id FROM orders WHERE id = 1";

export function orderById(db: Db, id: string) {
  return db.query(`SELECT id FROM ${TABLE} WHERE id = $1`, [id]);
}

export function ordersIn(db: Db, ids: string[]) {
  const marks = ids.map((_, i) => `$${i + 1}`).join(", ");
  return db.query(`SELECT id FROM orders WHERE id IN (${marks})`, ids);
}

export function filter(db: Db, column: "id" | "buyer", position: number, value: string) {
  return db.query(`SELECT id FROM orders WHERE ${column} = $${position}`, [value]);
}

export function recent(db: Db) {
  return db.query(`SELECT id FROM orders WHERE age < ${MAX_AGE}`);
}

// A tagged template binds its values.
export function tagged(id: string) {
  return sql`SELECT id FROM orders WHERE id = ${id}`;
}

export function ordersOf(db: Db, ids: string[]) {
  return db.query(`SELECT id FROM orders WHERE id IN (${ids.map((_, i) => `$${i + 1}`).join(", ")})`, ids);
}

export function byNumber(db: Db, id: string) {
  return db.query(`SELECT id FROM orders WHERE id = ${parseInt(id, 10)}`);
}
