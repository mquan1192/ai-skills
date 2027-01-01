Checked on Linux, 2026-12-22, with PostgreSQL 16.16, MySQL 8.0.46, MariaDB 10.11.14, SQLite 3.45.1 and 3.55.0. SQL Server and Oracle: from documentation, not run.

# SQL: what differs between engines, and safe schema change

Default settings of each engine. A project can change them (`sql_mode`, collation, isolation level): read its settings first. Codes such as `SQL-DDL-01` are rules of the pack (`q code rules sql`).

## Contents

- Same text, another result
- Transactions and locks
- Clients that hide an error
- What a plan command runs
- Safe schema change: PostgreSQL, MySQL, MariaDB, SQLite, SQL Server, Oracle
- Sources

## Same text, another result

PostgreSQL, MySQL, MariaDB, SQLite: run. SQL Server: from documentation, not run; "?" is not checked.

| Text | PostgreSQL | MySQL | MariaDB | SQLite | SQL Server |
|---|---|---|---|---|---|
| `5 / 2` | 2 | 2.5 | 2.5 | 2 | 2 |
| `'a' \|\| 'b'` | `ab` | 0, it means `OR` | 0 | `ab` | ? |
| column `'A' = 'a'` | false | true | true | false | by collation |
| column `'Phở' = 'pho'` | false | true | true | false | by collation |
| column `'はは' = 'ばば'` | false | true | false | false | by collation |
| text `code = 0`, value `'A1'` | error | true | true | false | ? |
| `NULL` with `ORDER BY x` | last | first | first | first | first |
| column missing in `GROUP BY` | error | error | any value | any value | ? |
| many `NULL` in a `UNIQUE` column | yes | yes | yes | yes | one only |
| text in an integer column | error | error | error | stored | ? |
| count after an `UPDATE` to the same value | 1 | 0 | 0 | 1 | ? |

- MySQL and MariaDB: `DELETE … WHERE code = 0` on a text column also deletes `A1`, because its number is 0. Give a text value: `code = '0'`.
- MySQL: a `UNIQUE` text column refuses `ばば` after `はは`. Codes and names that must differ need `utf8mb4_bin` or `utf8mb4_0900_as_cs`.
- MySQL and MariaDB count changed rows, not found rows: 0 can mean "already so".
- SQLite checks types only in a table created with `STRICT`.

## Transactions and locks

| | PostgreSQL | MySQL | MariaDB | SQLite | SQL Server |
|---|---|---|---|---|---|
| default level | read committed | repeatable read | repeatable read | serializable, one writer | read committed |
| lost update at repeatable read | error 40001 | silent | silent | locked error | ? |
| a statement fails, then `COMMIT` | nothing is kept | the rest is kept | the rest is kept | the rest is kept | the rest may be kept |
| DDL inside a transaction | rolls back | commits it | commits it | rolls back | ? |
| default wait for a row lock | no limit | 50 s | 50 s | 0 s | no limit |
| default wait of DDL | no limit | 1 year | 1 day | 0 s | no limit |

- MySQL and MariaDB: a lock wait timeout (error 1205) undoes only the statement; a deadlock (1213) undoes the whole transaction. After 1205, `ROLLBACK` and start again.
- MariaDB: `innodb_snapshot_isolation = ON` turns the lost update into error 1020. It is off in 10.11.
- SQL Server: `SET XACT_ABORT ON` makes a run-time error roll back the transaction; an error from `RAISERROR` does not (documentation). Readers wait for writers unless `READ_COMMITTED_SNAPSHOT` is on; it is on by default only in Azure SQL.

## Clients that hide an error

- `psql -f file.sql` goes on after an error and exits with 0. With `-1` alone it rolls everything back and still exits with 0. Use `psql -v ON_ERROR_STOP=1 -1 -f file.sql` (exit code 3).
- `mysql` and `mariadb` stop at the first error with exit code 1; what ran before stays.
- `sqlite3 db < file.sql` exits with 1 but runs the statements after the error: add `-bail`.
- `sqlcmd` returns an error code only with `-b` (documentation).

## What a plan command runs

- PostgreSQL: `EXPLAIN ANALYZE` runs the statement, a write too; plain `EXPLAIN` does not (`SQL-TXN-05`).
- MySQL, run on 8.0.46: `EXPLAIN ANALYZE` changed no row for `INSERT`, `UPDATE`, `DELETE` or `REPLACE`, but it runs a `SELECT` with every function in it. Other versions were not run.
- MariaDB: the plan command with real times is `ANALYZE`, and `ANALYZE DELETE …` deletes the rows; `EXPLAIN ANALYZE` is a syntax error. Plain `EXPLAIN` calls a stored function marked `DETERMINISTIC` while it plans, also one that writes.
- SQLite: `EXPLAIN QUERY PLAN` and `EXPLAIN` run nothing.
- SQL Server (documentation): `SET SHOWPLAN_XML ON` shows the plan and runs nothing; `SET STATISTICS XML ON` runs the statement.

## Safe schema change

### PostgreSQL: run on 16.16

- First `SET lock_timeout = '3s'`. While an `ALTER TABLE` waits, every later query on the table waits behind it (`SQL-DDL-04`).
- `ADD COLUMN … NOT NULL DEFAULT 5` or `DEFAULT now()` does not rewrite the table. `gen_random_uuid()`, `clock_timestamp()`, an identity or a stored generated column does (`SQL-DDL-02`).
- `NOT NULL` on a large table, after the old code has stopped writing `NULL` and the old rows are filled: add `CHECK (c IS NOT NULL) NOT VALID`, run `VALIDATE CONSTRAINT` in a later transaction, then `SET NOT NULL` does not read the rows again. A foreign key: the first two steps (`SQL-DDL-03`). `NOT VALID` with a `NULL` row left: an update of another column of that row fails, and so does an insert by the old code. A foreign key fails only on an insert or a change of its own column.
- `CREATE INDEX` blocks writes. `CREATE INDEX CONCURRENTLY` does not, but it cannot run in a transaction, and a failure leaves an `INVALID` index to drop (`SQL-DDL-01`).
- `varchar(10)` to `varchar(50)` or `text` keeps the table; `int` to `bigint` rewrites it: add a new column, fill it in batches, switch.

### MySQL: run on 8.0.46

- Name the algorithm: `ALGORITHM=INSTANT` (add or drop a column) or `ALGORITHM=INPLACE, LOCK=NONE` (index, `NOT NULL`). An `ALTER` that cannot do it then fails at once. Without a name MySQL takes the lightest way that the change allows, so most changes do not copy; one that needs a copy makes it and blocks writes meanwhile, and nothing says so.
- These need the copy: `int` to `bigint`, a `CHECK`, a foreign key while `foreign_key_checks` is on, and a `varchar` that grows past 255 bytes (`varchar(60)` to `varchar(100)` in `utf8mb4`).
- First `SET lock_wait_timeout = 5`: a waiting `ALTER` blocks every later `SELECT`.
- One DDL statement for each migration step: a failed step cannot be rolled back.

### MariaDB: run on 10.11.14

- The points for MySQL hold: each was run here too, and named algorithms accept and refuse the same changes.

### SQLite: run on 3.45.1 and 3.55.0

- `ALTER TABLE` renames, adds and drops columns; a new `NOT NULL` column needs a constant default. `ADD CONSTRAINT … CHECK` and `SET NOT NULL` work in 3.55.0 and are syntax errors in 3.45.1.
- Another type: create a new table, copy, drop the old one, rename. Set `PRAGMA foreign_keys = OFF` before `BEGIN` (inside a transaction it does nothing), or `DROP TABLE` also deletes the child rows that cascade. Then run `PRAGMA foreign_key_check`.
- Foreign keys are off in each new connection until `PRAGMA foreign_keys = ON`.

### SQL Server: from documentation, not run

- `ONLINE = ON` for an index exists only in the Enterprise edition (and Enterprise Developer), and in Azure SQL. An offline build of a nonclustered index lets readers in, not writers; an online build still waits for open transactions at its start and end.
- A `NOT NULL` column with a constant default is instant in the Enterprise edition; with `NEWID()` it locks the table until all rows are written.
- First `SET LOCK_TIMEOUT 3000`.
- A constraint enabled again without `WITH CHECK CHECK CONSTRAINT` is not tested against the old rows.

### Oracle: from documentation, not run

- The empty string is `NULL`; it follows that `note = ''` is never true and that a `NOT NULL` text column refuses `''`.
- A DDL statement commits the open transaction.
- Nothing else about Oracle was checked: read its documentation.

## Sources

Ideas only. SQL Server: [sql-docs](https://github.com/MicrosoftDocs/sql-docs) (CC BY 4.0), commit 3627e12. Oracle: [python-oracledb](https://github.com/oracle/python-oracledb) documentation (UPL 1.0 or Apache-2.0), commit dd404e6. Read on 2026-12-22.
