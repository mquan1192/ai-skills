-- SQL-DDL-01
CREATE TABLE invoice (id bigint PRIMARY KEY, customer_id bigint NOT NULL);
-- In production this table is in use: every write waits until the index is built.
CREATE INDEX invoice_customer_idx ON invoice (customer_id);

-- SQL-DDL-02
CREATE TABLE payment (id bigint PRIMARY KEY);
INSERT INTO payment SELECT g FROM generate_series(1, 1000) AS g;
-- One value per row: the whole table is written again while nobody can read it.
ALTER TABLE payment ADD COLUMN public_id uuid NOT NULL DEFAULT gen_random_uuid();

-- SQL-DDL-03
CREATE TABLE customer (id bigint PRIMARY KEY);
CREATE TABLE contract (id bigint PRIMARY KEY, customer_id bigint);
-- Both tables refuse writes while every contract is checked.
ALTER TABLE contract ADD CONSTRAINT contract_customer_fk FOREIGN KEY (customer_id) REFERENCES customer (id);

-- SQL-DDL-04
CREATE TABLE ticket (id bigint PRIMARY KEY);
-- One long report on ticket makes this wait, and all new queries queue behind it.
ALTER TABLE ticket ADD COLUMN note text;

-- SQL-DDL-05
CREATE TABLE product (
  code text NOT NULL,
  price numeric(12, 2) CHECK (price >= 0),
  deleted_at timestamptz,
  UNIQUE (code, deleted_at)
);
INSERT INTO product VALUES ('A-1', NULL, NULL), ('A-1', 5, NULL);
SELECT count(*) AS live_a1 FROM product AS p WHERE p.code = 'A-1' AND p.deleted_at IS NULL; -- 2, with no price

-- SQL-DDL-06
CREATE TABLE fee (id integer PRIMARY KEY, amount double precision NOT NULL);
INSERT INTO fee VALUES (1, 0.1), (2, 0.2);
SELECT sum(f.amount) = 0.3 AS is_exact FROM fee AS f; -- false

-- SQL-DDL-07
SET TIME ZONE 'Asia/Tokyo';
CREATE TABLE parcel (
  id integer PRIMARY KEY,
  created_at timestamptz NOT NULL DEFAULT timezone('utc', now())
);
INSERT INTO parcel (id) VALUES (1);
SELECT extract(epoch FROM now() - p.created_at) / 3600 >= 9 AS nine_hours_off FROM parcel AS p; -- true
RESET timezone;

-- SQL-DDL-08
CREATE SCHEMA IF NOT EXISTS app;
CREATE TABLE app.staff (login text PRIMARY KEY);
-- A caller makes a temporary table staff, or sets search_path, and is an admin.
CREATE FUNCTION app.is_staff(who text) RETURNS boolean
LANGUAGE plpgsql STABLE SECURITY DEFINER AS $$
BEGIN
  RETURN EXISTS (SELECT 1 FROM staff AS s WHERE s.login = who);
END;
$$;

-- SQL-DDL-09
-- MariaDB, MySQL (not PostgreSQL, so it stands in a comment):
-- CREATE TABLE shop (id int PRIMARY KEY, name varchar(20)) CHARACTER SET utf8mb3;
-- INSERT INTO shop VALUES (1, '𠮷日');
-- Strict mode: error 1366. Without strict mode: the text is stored with '?' in place of the kanji.
-- "CHARACTER SET utf8" gives the same three-byte set in many versions.
SELECT octet_length('𠮷') AS bytes_needed; -- 4

-- SQL-DDL-10
-- SQL Server (not PostgreSQL, so it stands in a comment):
-- CREATE TABLE dish (id int PRIMARY KEY, name varchar(30));
-- INSERT INTO dish VALUES (1, 'Phở, bánh mì, chè đậu');
-- The literal passes through the code page of the database: letters it lacks are lost.
SELECT char_length('東京都港区') AS characters, octet_length('東京都港区') AS bytes; -- 5, 15

-- SQL-QUERY-01
CREATE TABLE client (id integer PRIMARY KEY);
CREATE TABLE orders (id integer PRIMARY KEY, client_id integer NOT NULL, status text NOT NULL);
INSERT INTO client VALUES (1), (2);
INSERT INTO orders VALUES (10, 1, 'open');
SELECT count(*) AS clients_listed -- 1: the client without an open order is gone
FROM client AS c
LEFT JOIN orders AS o ON c.id = o.client_id
WHERE o.status = 'open';

-- SQL-QUERY-02
CREATE TABLE country (code text PRIMARY KEY, region text);
CREATE TABLE branch (id integer PRIMARY KEY, country_code text);
INSERT INTO country VALUES ('JP', 'asia'), ('VN', NULL);
INSERT INTO branch VALUES (1, 'JP'), (2, NULL);
SELECT count(*) AS without_branch FROM country AS c WHERE c.code NOT IN (SELECT b.country_code FROM branch AS b); -- 0
SELECT count(*) AS not_asia FROM country AS c WHERE c.region <> 'asia'; -- 0
SELECT count(*) AS no_region FROM country AS c WHERE c.region = NULL; -- 0

-- SQL-QUERY-03
CREATE TABLE sale (id integer PRIMARY KEY, sold_at timestamp NOT NULL);
INSERT INTO sale VALUES (1, '2026-01-31 00:00'), (2, '2026-01-31 18:30'), (3, '2026-02-01 00:00');
SELECT count(*) AS january_sales -- 1: the last day ends at 00:00
FROM sale AS s
WHERE s.sold_at BETWEEN '2026-01-01' AND '2026-01-31';
SELECT count(*) AS last_day FROM sale AS s WHERE s.sold_at::date = '2026-01-31'; -- no plain index can help

-- SQL-QUERY-04
CREATE TABLE visit (id integer PRIMARY KEY, seen_at timestamptz NOT NULL);
SET TIME ZONE 'UTC';
INSERT INTO visit VALUES (1, '2026-03-01 08:00+09'), (2, '2026-03-01 10:00+09');
SELECT v.seen_at::date AS visit_day, count(*) AS visits -- 28 Feb and 1 Mar, for one day in Tokyo
FROM visit AS v
GROUP BY v.seen_at::date
ORDER BY visit_day;

-- SQL-QUERY-05
WITH RECURSIVE due (n, due_on) AS (
  SELECT 0, date '2026-01-31'
  UNION ALL
  SELECT d.n + 1, (d.due_on + interval '1 month')::date FROM due AS d WHERE d.n < 2
)
SELECT d.n, d.due_on FROM due AS d ORDER BY d.n; -- 31 Jan, 28 Feb, 28 Mar

-- SQL-QUERY-06
CREATE TABLE bill (id integer PRIMARY KEY, total numeric(12, 2) NOT NULL);
CREATE TABLE bill_line (bill_id integer NOT NULL, qty integer NOT NULL);
CREATE TABLE bill_count (bill_id integer PRIMARY KEY, qty integer NOT NULL);
INSERT INTO bill VALUES (1, 100);
INSERT INTO bill_line VALUES (1, 2), (1, 3);
INSERT INTO bill_count VALUES (1, 0);
SELECT sum(b.total) AS billed FROM bill AS b INNER JOIN bill_line AS l ON b.id = l.bill_id; -- 200
UPDATE bill_count AS c SET qty = c.qty + l.qty FROM bill_line AS l WHERE l.bill_id = c.bill_id;
SELECT c.qty AS counted FROM bill_count AS c; -- 2 or 3, not 5

-- SQL-QUERY-07
CREATE TABLE receipt (id integer PRIMARY KEY, day date NOT NULL);
INSERT INTO receipt SELECT g, '2026-01-05' FROM generate_series(1, 6) AS g;
SELECT r.id FROM receipt AS r LIMIT 3;
SELECT r.id FROM receipt AS r ORDER BY r.day LIMIT 3 OFFSET 0;
-- Another session changes a row between the two pages.
UPDATE receipt SET day = '2026-01-05' WHERE id = 2;
SELECT r.id FROM receipt AS r ORDER BY r.day LIMIT 3 OFFSET 3; -- 2 comes again, one row never comes

-- SQL-QUERY-08
CREATE TABLE shipment (shipment_id integer PRIMARY KEY);
CREATE TABLE cancelled (ref_id integer PRIMARY KEY);
INSERT INTO shipment VALUES (1), (2), (3);
INSERT INTO cancelled VALUES (2);
-- cancelled has no shipment_id: the name means shipment.shipment_id and is always equal.
SELECT count(*) AS to_delete FROM shipment WHERE shipment_id IN (SELECT shipment_id FROM cancelled); -- 3, not 1
DELETE FROM shipment WHERE shipment_id IN (SELECT shipment_id FROM cancelled);
SELECT count(*) AS left_over FROM shipment; -- 0

-- SQL-QUERY-09
CREATE TABLE ledger (id integer PRIMARY KEY, owner text NOT NULL);
INSERT INTO ledger VALUES (1, 'a'), (2, 'b');
CREATE FUNCTION count_owned(who text) RETURNS bigint LANGUAGE plpgsql AS $$
DECLARE n bigint;
BEGIN
  EXECUTE 'SELECT count(*) FROM ledger WHERE owner = ''' || who || '''' INTO n;
  RETURN n;
END;
$$;
SELECT count_owned('x'' OR ''1''=''1') AS owned; -- 2

-- SQL-TXN-01
CREATE TABLE stock (id integer PRIMARY KEY, qty integer NOT NULL);
INSERT INTO stock VALUES (1, 10);
BEGIN;
SELECT s.qty FROM stock AS s WHERE s.id = 1; -- the program reads 10 and computes 10 - 3
-- Another session does the same with 10 - 4 and commits; its change is lost.
UPDATE stock SET qty = 7 WHERE id = 1;
COMMIT;

-- SQL-TXN-02
CREATE TABLE booking (room integer NOT NULL, day date NOT NULL, guest text NOT NULL);
-- Two sessions can both find no row and both insert.
INSERT INTO booking (room, day, guest)
SELECT 1, '2026-04-01', 'a'
WHERE NOT EXISTS (SELECT 1 FROM booking AS b WHERE b.room = 1 AND b.day = '2026-04-01');

-- SQL-TXN-03
CREATE TABLE account (id integer PRIMARY KEY, balance numeric(12, 2) NOT NULL);
INSERT INTO account VALUES (1, 100), (2, 100);
BEGIN; -- transfer 2 to 1; a transfer 1 to 2 at the same time locks 1 first
UPDATE account SET balance = balance - 10 WHERE id = 2;
UPDATE account SET balance = balance + 10 WHERE id = 1;
COMMIT;

-- SQL-TXN-04
CREATE TABLE event (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, body text NOT NULL);
CREATE TABLE sync_state (last_id bigint NOT NULL);
INSERT INTO event (body) VALUES ('a'), ('b');
INSERT INTO sync_state VALUES (1);
-- Id 1 may still be uncommitted when id 2 is read; after last_id = 2 it is never read.
SELECT e.id, e.body FROM event AS e WHERE e.id > (SELECT max(s.last_id) FROM sync_state AS s) ORDER BY e.id;
UPDATE sync_state SET last_id = (SELECT max(e.id) FROM event AS e);

-- SQL-TXN-05
CREATE TABLE cart (id integer PRIMARY KEY);
INSERT INTO cart VALUES (1), (2);
-- "Only looking at the plan" deletes the rows.
EXPLAIN (ANALYZE, COSTS OFF, TIMING OFF, SUMMARY OFF) DELETE FROM cart;
SELECT count(*) AS left_over FROM cart; -- 0

-- SQL-TXN-06
-- SQLite, MariaDB, MySQL (not PostgreSQL, so it stands in a comment):
-- CREATE TABLE item (id INTEGER PRIMARY KEY, name TEXT, price INTEGER);
-- CREATE TABLE item_photo (id INTEGER PRIMARY KEY, item_id INTEGER REFERENCES item (id) ON DELETE CASCADE);
-- REPLACE INTO item (id, name) VALUES (1, 'new name');
-- The price is NULL and the photos of item 1 are deleted.
SELECT 'REPLACE is a delete followed by an insert' AS note;

-- SQL-TXN-07
CREATE TABLE journal (id integer PRIMARY KEY);
CREATE FUNCTION add_journal(first_id integer, second_id integer) RETURNS void LANGUAGE plpgsql AS $$
BEGIN
  INSERT INTO journal VALUES (first_id);
  INSERT INTO journal VALUES (second_id);
EXCEPTION
  WHEN OTHERS THEN NULL;
END;
$$;
SELECT add_journal(1, 1);
SELECT count(*) AS written FROM journal; -- 0, and nobody is told
