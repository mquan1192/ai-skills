-- SQL-DDL-01
CREATE TABLE invoice (id bigint PRIMARY KEY, customer_id bigint NOT NULL);
-- Not inside BEGIN ... COMMIT; the migration tool runs this file without a transaction.
CREATE INDEX CONCURRENTLY invoice_customer_idx ON invoice (customer_id);
-- A failed build leaves an invalid index: drop it, then build again.
SELECT count(*) AS invalid_indexes
FROM pg_index AS i WHERE i.indrelid = 'invoice'::regclass AND NOT i.indisvalid;

-- SQL-DDL-02
CREATE TABLE payment (id bigint PRIMARY KEY);
INSERT INTO payment SELECT g FROM generate_series(1, 1000) AS g;
ALTER TABLE payment ADD COLUMN public_id uuid;
ALTER TABLE payment ALTER COLUMN public_id SET DEFAULT gen_random_uuid();
UPDATE payment SET public_id = gen_random_uuid() WHERE id BETWEEN 1 AND 500 AND public_id IS NULL;
UPDATE payment SET public_id = gen_random_uuid() WHERE id BETWEEN 501 AND 1000 AND public_id IS NULL;
-- Then CHECK (public_id IS NOT NULL) NOT VALID, VALIDATE CONSTRAINT, SET NOT NULL.

-- SQL-DDL-03
CREATE TABLE customer (id bigint PRIMARY KEY);
CREATE TABLE contract (id bigint PRIMARY KEY, customer_id bigint);
ALTER TABLE contract
ADD CONSTRAINT contract_customer_fk FOREIGN KEY (customer_id) REFERENCES customer (id) NOT VALID;
-- In a later transaction: this reads all rows, but writes go on.
ALTER TABLE contract VALIDATE CONSTRAINT contract_customer_fk;

-- SQL-DDL-04
CREATE TABLE ticket (id bigint PRIMARY KEY);
SET lock_timeout = '3s';
-- If the lock is not free this fails quickly; run the migration again later.
ALTER TABLE ticket ADD COLUMN note text;
RESET lock_timeout;

-- SQL-DDL-05
CREATE TABLE product (
  code text NOT NULL,
  price numeric(12, 2) NOT NULL CHECK (price >= 0),
  deleted_at timestamptz
);
CREATE UNIQUE INDEX product_live_code ON product (code) WHERE deleted_at IS NULL;
INSERT INTO product VALUES ('A-1', 5, NULL), ('A-1', 6, NULL) ON CONFLICT DO NOTHING;
SELECT count(*) AS live_a1 FROM product AS p WHERE p.code = 'A-1' AND p.deleted_at IS NULL; -- 1

-- SQL-DDL-06
CREATE TABLE fee (id integer PRIMARY KEY, amount numeric(12, 2) NOT NULL);
INSERT INTO fee VALUES (1, 0.1), (2, 0.2);
SELECT sum(f.amount) = 0.3 AS is_exact FROM fee AS f; -- true

-- SQL-DDL-07
SET TIME ZONE 'Asia/Tokyo';
CREATE TABLE parcel (id integer PRIMARY KEY, created_at timestamptz NOT NULL DEFAULT now());
INSERT INTO parcel (id) VALUES (1);
SELECT extract(epoch FROM now() - p.created_at) / 3600 >= 9 AS nine_hours_off FROM parcel AS p; -- false
RESET timezone;

-- SQL-DDL-08
CREATE SCHEMA IF NOT EXISTS app;
CREATE TABLE app.staff (login text PRIMARY KEY);
-- pg_temp stands last on purpose: without it, temporary tables are searched first.
CREATE FUNCTION app.is_staff(who text) RETURNS boolean
LANGUAGE plpgsql STABLE SECURITY DEFINER SET search_path = pg_catalog, app, pg_temp AS $$
BEGIN
  RETURN EXISTS (SELECT 1 FROM staff AS s WHERE s.login = who);
END;
$$;

-- SQL-DDL-09
-- MariaDB, MySQL (not PostgreSQL, so it stands in a comment):
-- SET NAMES utf8mb4;
-- CREATE TABLE shop (id int PRIMARY KEY, name varchar(20)) CHARACTER SET utf8mb4;
-- INSERT INTO shop VALUES (1, '𠮷日');
SELECT octet_length('𠮷') AS bytes_needed; -- 4

-- SQL-DDL-10
-- SQL Server (not PostgreSQL, so it stands in a comment):
-- CREATE TABLE dish (id int PRIMARY KEY, name nvarchar(50));
-- INSERT INTO dish VALUES (1, N'Phở, bánh mì, chè đậu');
-- In PostgreSQL varchar(n) counts characters, so no change is needed there.
SELECT char_length('東京都港区'::varchar(5)) AS characters; -- 5

-- SQL-QUERY-01
CREATE TABLE client (id integer PRIMARY KEY);
CREATE TABLE orders (id integer PRIMARY KEY, client_id integer NOT NULL, status text NOT NULL);
INSERT INTO client VALUES (1), (2);
INSERT INTO orders VALUES (10, 1, 'open');
SELECT count(*) AS clients_listed -- 2
FROM client AS c
LEFT JOIN orders AS o ON c.id = o.client_id AND o.status = 'open';

-- SQL-QUERY-02
CREATE TABLE country (code text PRIMARY KEY, region text);
CREATE TABLE branch (id integer PRIMARY KEY, country_code text);
INSERT INTO country VALUES ('JP', 'asia'), ('VN', NULL);
INSERT INTO branch VALUES (1, 'JP'), (2, NULL);
SELECT count(*) AS without_branch
FROM country AS c WHERE NOT EXISTS (SELECT 1 FROM branch AS b WHERE b.country_code = c.code); -- 1
SELECT count(*) AS not_asia FROM country AS c WHERE c.region IS DISTINCT FROM 'asia'; -- 1
SELECT count(*) AS no_region FROM country AS c WHERE c.region IS NULL; -- 1

-- SQL-QUERY-03
CREATE TABLE sale (id integer PRIMARY KEY, sold_at timestamp NOT NULL);
INSERT INTO sale VALUES (1, '2026-01-31 00:00'), (2, '2026-01-31 18:30'), (3, '2026-02-01 00:00');
SELECT count(*) AS january_sales -- 2
FROM sale AS s
WHERE s.sold_at >= '2026-01-01' AND s.sold_at < '2026-02-01';
SELECT count(*) AS last_day FROM sale AS s WHERE s.sold_at >= '2026-01-31' AND s.sold_at < '2026-02-01';

-- SQL-QUERY-04
CREATE TABLE visit (id integer PRIMARY KEY, seen_at timestamptz NOT NULL);
SET TIME ZONE 'UTC';
INSERT INTO visit VALUES (1, '2026-03-01 08:00+09'), (2, '2026-03-01 10:00+09');
SELECT (v.seen_at AT TIME ZONE 'Asia/Tokyo')::date AS visit_day, count(*) AS visits -- 1 Mar: 2
FROM visit AS v
GROUP BY (v.seen_at AT TIME ZONE 'Asia/Tokyo')::date
ORDER BY visit_day;

-- SQL-QUERY-05
SELECT n, (date '2026-01-31' + n * interval '1 month')::date AS due_on -- 31 Jan, 28 Feb, 31 Mar
FROM generate_series(0, 2) AS n
ORDER BY n;

-- SQL-QUERY-06
CREATE TABLE bill (id integer PRIMARY KEY, total numeric(12, 2) NOT NULL);
CREATE TABLE bill_line (bill_id integer NOT NULL, qty integer NOT NULL);
CREATE TABLE bill_count (bill_id integer PRIMARY KEY, qty integer NOT NULL);
INSERT INTO bill VALUES (1, 100);
INSERT INTO bill_line VALUES (1, 2), (1, 3);
INSERT INTO bill_count VALUES (1, 0);
WITH line_sum AS (SELECT l.bill_id, sum(l.qty) AS qty FROM bill_line AS l GROUP BY l.bill_id)
SELECT sum(b.total) AS billed FROM bill AS b INNER JOIN line_sum AS s ON b.id = s.bill_id; -- 100
UPDATE bill_count AS c SET qty = c.qty + s.qty
FROM (SELECT l.bill_id, sum(l.qty) AS qty FROM bill_line AS l GROUP BY l.bill_id) AS s
WHERE s.bill_id = c.bill_id;
SELECT c.qty AS counted FROM bill_count AS c; -- 5

-- SQL-QUERY-07
CREATE TABLE receipt (id integer PRIMARY KEY, day date NOT NULL);
INSERT INTO receipt SELECT g, '2026-01-05' FROM generate_series(1, 6) AS g;
SELECT r.id FROM receipt AS r ORDER BY r.day, r.id LIMIT 3 OFFSET 0;
UPDATE receipt SET day = '2026-01-05' WHERE id = 2;
SELECT r.id FROM receipt AS r ORDER BY r.day, r.id LIMIT 3 OFFSET 3; -- 4, 5, 6

-- SQL-QUERY-08
CREATE TABLE shipment (shipment_id integer PRIMARY KEY);
CREATE TABLE cancelled (ref_id integer PRIMARY KEY);
INSERT INTO shipment VALUES (1), (2), (3);
INSERT INTO cancelled VALUES (2);
-- With the alias, a wrong name (c.shipment_id) is an error instead of a full delete.
SELECT count(*) AS to_delete FROM shipment AS s WHERE s.shipment_id IN (SELECT c.ref_id FROM cancelled AS c); -- 1
DELETE FROM shipment AS s WHERE s.shipment_id IN (SELECT c.ref_id FROM cancelled AS c);
SELECT count(*) AS left_over FROM shipment; -- 2

-- SQL-QUERY-09
CREATE TABLE ledger (id integer PRIMARY KEY, owner text NOT NULL);
INSERT INTO ledger VALUES (1, 'a'), (2, 'b');
CREATE FUNCTION count_owned(tab text, who text) RETURNS bigint LANGUAGE plpgsql AS $$
DECLARE n bigint;
BEGIN
  EXECUTE format('SELECT count(*) FROM %I WHERE owner = $1', tab) INTO n USING who;
  RETURN n;
END;
$$;
SELECT count_owned('ledger', 'x'' OR ''1''=''1') AS owned; -- 0

-- SQL-TXN-01
CREATE TABLE stock (id integer PRIMARY KEY, qty integer NOT NULL);
INSERT INTO stock VALUES (1, 10);
-- The program checks that one row came back; no row means too little stock.
UPDATE stock SET qty = qty - 3 WHERE id = 1 AND qty >= 3 RETURNING qty;

-- SQL-TXN-02
CREATE TABLE booking (room integer NOT NULL, day date NOT NULL, guest text NOT NULL, UNIQUE (room, day));
-- No row returned means that the room is already taken.
INSERT INTO booking (room, day, guest) VALUES (1, '2026-04-01', 'a')
ON CONFLICT (room, day) DO NOTHING
RETURNING guest;

-- SQL-TXN-03
CREATE TABLE account (id integer PRIMARY KEY, balance numeric(12, 2) NOT NULL);
INSERT INTO account VALUES (1, 100), (2, 100);
BEGIN;
SELECT a.id FROM account AS a WHERE a.id IN (2, 1) ORDER BY a.id FOR UPDATE; -- always 1, then 2
UPDATE account SET balance = balance - 10 WHERE id = 2;
UPDATE account SET balance = balance + 10 WHERE id = 1;
COMMIT;

-- SQL-TXN-04
CREATE TABLE event (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, body text NOT NULL, made_at timestamptz DEFAULT now());
CREATE TABLE event_copy (id bigint PRIMARY KEY, body text NOT NULL);
INSERT INTO event (body) VALUES ('a'), ('b');
-- The window is longer than the longest write transaction; repeated rows do no harm.
INSERT INTO event_copy (id, body)
SELECT e.id, e.body FROM event AS e WHERE e.made_at >= now() - interval '1 hour'
ON CONFLICT (id) DO UPDATE SET body = excluded.body;
SELECT count(*) AS copied FROM event_copy; -- 2

-- SQL-TXN-05
CREATE TABLE cart (id integer PRIMARY KEY);
INSERT INTO cart VALUES (1), (2);
BEGIN;
EXPLAIN (ANALYZE, COSTS OFF, TIMING OFF, SUMMARY OFF) DELETE FROM cart;
ROLLBACK;
SELECT count(*) AS left_over FROM cart; -- 2

-- SQL-TXN-06
CREATE TABLE item (id integer PRIMARY KEY, name text, price integer);
INSERT INTO item VALUES (1, 'old name', 300);
-- The same in SQLite. MariaDB, MySQL: INSERT ... ON DUPLICATE KEY UPDATE.
INSERT INTO item (id, name) VALUES (1, 'new name') ON CONFLICT (id) DO UPDATE SET name = excluded.name;
SELECT i.name, i.price FROM item AS i; -- new name, 300

-- SQL-TXN-07
CREATE TABLE journal (id integer PRIMARY KEY);
CREATE FUNCTION add_journal(first_id integer, second_id integer) RETURNS text LANGUAGE plpgsql AS $$
BEGIN
  INSERT INTO journal VALUES (first_id);
  INSERT INTO journal VALUES (second_id);
  RETURN 'written';
EXCEPTION
  WHEN unique_violation THEN RETURN 'refused: ' || SQLERRM;
END;
$$;
SELECT left(add_journal(1, 1), 7) AS outcome; -- refused
