CREATE TABLE cart (id integer PRIMARY KEY, qty integer NOT NULL);
INSERT INTO cart VALUES (1, 1), (2, 2), (3, 3), (4, 4);

EXPLAIN ANALYZE DELETE FROM cart WHERE id = 1; -- flagged
explain (analyze, buffers) update cart set qty = 0 where id = 2; -- flagged
EXPLAIN (COSTS OFF, ANALYZE) INSERT INTO cart VALUES (5, 5); -- flagged
EXPLAIN ANALYZE VERBOSE DELETE FROM cart; -- flagged
EXPLAIN ANALYSE DELETE FROM cart WHERE id = 3; -- flagged
EXPLAIN (ANALYZE, TIMING OFF) WITH gone AS (DELETE FROM cart RETURNING id) SELECT count(*) FROM gone; -- flagged

EXPLAIN ANALYZE UPDATE cart SET qty = 0; -- flagged
BEGIN;
SELECT count(*) FROM cart;
ROLLBACK;
