Checked with PostgreSQL 16.16, MySQL 8.0.46, MariaDB 10.11.14, SQLite 3.45.1 and 3.55.0, and sqlfluff 4.6.1 on Linux, 2026-12-22.

# SQL: ten faults with Bad / Good pairs

A code such as `SQL-TXN-01` names a rule of the pack: `q code rules sql --code SQL-TXN-01` prints it. "Found by" names the check that reports the fault: a sqlfluff rule, or a pattern of `q code lang-scan`; `read` means that only a reader finds it. A project rule wins over this file.

The blocks are PostgreSQL, except pair 10. They use these tables: `customers (id, country)`, `orders (id, customer_id, status, total, ordered_at, updated_at)`, `order_lines (order_id, item_id, qty)`, `stock (item_id, qty)`. Other engines: `sql-dialects.md`.

## Contents

1 filter of a `LEFT JOIN` · 2 `NULL` in a test · 3 end of a month · 4 `UPDATE` from several rows · 5 wrong column in a subquery · 6 lost update · 7 check, then insert · 8 reading only new rows · 9 `EXPLAIN ANALYZE` · 10 `REPLACE`

## Pairs

### 1. `SQL-QUERY-01`: a filter on the right table in `WHERE` undoes the `LEFT JOIN`

```sql
-- Bad: a customer without an open order is not listed
SELECT c.id, o.id AS order_id
FROM customers AS c
LEFT JOIN orders AS o ON o.customer_id = c.id
WHERE o.status = 'open';
```

```sql
-- Good: every customer is listed
SELECT c.id, o.id AS order_id
FROM customers AS c
LEFT JOIN orders AS o ON o.customer_id = c.id AND o.status = 'open';
```

A filter on the left table goes in `WHERE`; in `ON` it removes no row. `WHERE o.id IS NULL` is right when you look for customers without a match. Found by: read.

### 2. `SQL-QUERY-02`: `NOT IN` and `<>` drop rows as soon as a `NULL` is there

```sql
-- Bad: no row at all when one order has no customer_id
SELECT c.id FROM customers AS c
WHERE c.id NOT IN (SELECT o.customer_id FROM orders AS o);
-- a customer without a country is missing
SELECT c.id FROM customers AS c WHERE c.country <> 'JP';
```

```sql
-- Good
SELECT c.id FROM customers AS c
WHERE NOT EXISTS (SELECT 1 FROM orders AS o WHERE o.customer_id = c.id);
SELECT c.id FROM customers AS c WHERE c.country IS DISTINCT FROM 'JP';
```

MySQL and MariaDB: `NOT (c.country <=> 'JP')`. Found by: read; sqlfluff `convention.is_null` reports only `= NULL` and `<> NULL`.

### 3. `SQL-QUERY-03`: `BETWEEN` two dates ends at 00:00 of the last day

```sql
-- Bad: orders of 31 January after midnight are missing
SELECT sum(o.total) FROM orders AS o
WHERE o.ordered_at BETWEEN '2026-01-01' AND '2026-01-31';
```

```sql
-- Good
SELECT sum(o.total) FROM orders AS o
WHERE o.ordered_at >= '2026-01-01' AND o.ordered_at < '2026-02-01';
```

A cast (`o.ordered_at::date = …`) gives the right rows, but a plain index on the column is not used. Found by: read.

### 4. `SQL-QUERY-06`: `UPDATE … FROM` applies one matching row, not all

```sql
-- Bad: two lines of 2 and 3 pieces take only one of them from the stock, without an error
UPDATE stock AS s SET qty = s.qty - l.qty
FROM order_lines AS l
WHERE l.item_id = s.item_id;
```

```sql
-- Good: one row for each key before the join
UPDATE stock AS s SET qty = s.qty - l.qty
FROM (SELECT item_id, sum(qty) AS qty FROM order_lines GROUP BY item_id) AS l
WHERE l.item_id = s.item_id;
```

In a `SELECT` the same join counts a value twice: `sum(o.total)` over `orders` joined to `order_lines`. Found by: read.

### 5. `SQL-QUERY-08`: a wrong column name in a subquery means the outer table

`cancelled` has one column, `id`.

```sql
-- Bad: cancelled has no order_id, so this compares shipments.order_id with itself and deletes every row
DELETE FROM shipments
WHERE order_id IN (SELECT order_id FROM cancelled);
```

```sql
-- Good: with the alias, a wrong name is an error
DELETE FROM shipments AS x
WHERE x.order_id IN (SELECT c.id FROM cancelled AS c);
```

Found by: read. sqlfluff `references.qualification` reports it only in a `SELECT`: lint the `SELECT count(*)` that you run before the `DELETE`.

### 6. `SQL-TXN-01`: read, compute, write loses the change of another session

```sql
-- Bad: the program reads 10, computes 10 - 3 and writes 7
BEGIN;
SELECT qty FROM stock WHERE item_id = 1;
UPDATE stock SET qty = 7 WHERE item_id = 1;
COMMIT;
```

```sql
-- Good: no changed row means too little stock, so the program checks the row count
UPDATE stock SET qty = qty - 3 WHERE item_id = 1 AND qty >= 3;
```

When the program must compute: `SELECT … FOR UPDATE` first. `REPEATABLE READ` turns the loss into an error in PostgreSQL, but not in MySQL 8.0 or MariaDB 10.11. Found by: read.

### 7. `SQL-TXN-02`: two sessions both find no row, and both insert

```sql
-- Bad: the room is booked twice
INSERT INTO bookings (room_id, day)
SELECT 1, '2026-04-01'
WHERE NOT EXISTS (SELECT 1 FROM bookings AS b WHERE b.room_id = 1 AND b.day = '2026-04-01');
```

```sql
-- Good: the constraint, added once by a migration, decides; no returned row means that the room is taken
ALTER TABLE bookings ADD UNIQUE (room_id, day);
INSERT INTO bookings (room_id, day) VALUES (1, '2026-04-01')
ON CONFLICT (room_id, day) DO NOTHING
RETURNING room_id;
```

Found by: read.

### 8. `SQL-TXN-04`: "id greater than the last one" misses a row that commits late

```sql
-- Bad: order 1 commits after order 2 was read; the next read starts after 2
INSERT INTO orders_copy (id, total)
SELECT o.id, o.total FROM orders AS o
WHERE o.id > (SELECT coalesce(max(c.id), 0) FROM orders_copy AS c);
```

```sql
-- Good: a window longer than the longest write transaction and than the longest pause of this job, and an upsert
INSERT INTO orders_copy (id, total)
SELECT o.id, o.total FROM orders AS o
WHERE o.updated_at >= now() - interval '1 hour'
ON CONFLICT (id) DO UPDATE SET total = excluded.total;
```

Found by: read.

### 9. `SQL-TXN-05`: `EXPLAIN ANALYZE` runs the statement

```sql
-- Bad: the rows are gone
EXPLAIN ANALYZE DELETE FROM orders WHERE status = 'draft';
```

```sql
-- Good: the plan only
EXPLAIN DELETE FROM orders WHERE status = 'draft';
```

For real times, on a development copy: `BEGIN`, `EXPLAIN ANALYZE …`, `ROLLBACK`. Found by: `q code lang-scan` (`explain-analyze-write`); `ANALYZE DELETE …` of MariaDB needs a reader.

### 10. `SQL-TXN-06`: `REPLACE` deletes the row first (SQLite, MySQL, MariaDB)

```sql
-- Bad: the price of item 1 becomes NULL, and rows that cascade from item 1 are deleted
REPLACE INTO items (id, name) VALUES (1, 'new name');
```

```sql
-- Good (SQLite)
INSERT INTO items (id, name) VALUES (1, 'new name')
ON CONFLICT (id) DO UPDATE SET name = excluded.name;
```

MySQL and MariaDB: `INSERT … ON DUPLICATE KEY UPDATE name = 'new name'`. Found by: read.
