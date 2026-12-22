type Db = { query<T>(sql: string, values?: unknown[]): Promise<T[]> };

export function ordersOf(db: Db, buyer: string) {
  return db.query(`SELECT id FROM orders WHERE buyer = '${buyer}'`); // flagged
}

export function orderById(db: Db, id: string) {
  return db.query<{ id: string }>( // flagged
    `SELECT id, total
     FROM orders
     WHERE id = ${id}`,
  );
}

export function search(db: Db, word: string) {
  return db.query(`select id from tickets where title like '%${word}%'`); // flagged
}

export function rename(db: Db, name: string) {
  return db.query(`UPDATE stock SET name = "${name}" WHERE id = 1`); // flagged
}

export function add(db: Db, id: string) {
  return db.query(`INSERT INTO orders (id) VALUES (${id})`); // flagged
}

export function drop(db: Db, ids: string[]) {
  return db.query(`DELETE FROM orders WHERE id IN (${ids.join(",")})`); // flagged
}
