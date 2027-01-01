# Backend checklist

Numbers are plain numbers of this file, not codes of a rule pack: do not cite them in a review report that expects pack codes. "Source" is a key of the table at the end. "Run" names the version in which the row was proved with a tool; a row without it was only compared with its source.

## Contract

| No | Rule | How to check | Source |
|---|---|---|---|
| 1 | Pagination: a list endpoint has it from the first release, with a maximum set by the server and an opaque next token. Only an empty token ends the list; a short or empty page does not. Adding pagination later breaks clients. | Ask for a page above the maximum: it is lowered, not refused | AIP-158 |
| 2 | Errors: one shape. `application/problem+json` with `type`, `title`, `status`, `detail`, `instance`, unless the project already has its own. Clients branch on `type`, never on the text of `detail`. | One test for each error class | RFC9457 |
| 3 | Compatibility: a released version gets no removed or renamed field, no new required request field, no changed type, default or meaning of a value. | Diff of the OpenAPI or schema file | AIP-180 |

## Access and input

| No | Rule | How to check | Source |
|---|---|---|---|
| 4 | Function access: check the permission before the rest of the request is validated. "Not allowed" and "does not exist" give the same answer when existence is a secret. | Call without the right and with a broken body: refused, no validation text | AIP-211; ASVS 8.2.1 |
| 5 | Record access: check this record, not only the role. Load it through the caller's own scope. | Use the id of a second user's record: refused | ASVS 8.2.2; API1 |
| 6 | Fields: list the fields that may be written and the fields that are returned. Never return the whole entity. | Send an extra `role` field; read every field of the answer. Run: FastAPI 0.168, NestJS 12.7, Laravel 13.48, Rails 8.1 | ASVS 15.3.1, 15.3.3; API3 |
| 7 | SQL: values go in as parameters, also in `raw`, `whereRaw` and `where("…")`. A column or sort name comes from a fixed list. | Send `x' OR '1'='1`: no rows. Run: Django 6.1, Laravel 13.48, Rails 8.1 | ASVS 1.2.4 |
| 8 | Outbound URL: a URL from a user is checked against an allow list of scheme, host and port. Redirects are not followed unless the feature needs them; then each hop is checked. | Send an internal address, then a public one that redirects to it: both refused | ASVS 1.3.6, 15.3.2; API7 |

## Retry and jobs

| No | Rule | How to check | Source |
|---|---|---|---|
| 9 | Retry: a client repeats only idempotent methods, or a call it knows is safe to repeat. A timeout does not prove that the call failed. | A POST with automatic retry and no key is a finding | RFC9110 §9.2.2 |
| 10 | Backoff: a maximum number of attempts, a growing delay with jitter, and respect for `Retry-After`. Retry in one layer only, or the attempts multiply. | Count the attempts against a stub that always fails | A6; RFC9110 §10.2.3; "one layer" is general practice |
| 11 | Idempotency key: a POST that creates or charges accepts one. Insert the key under a unique constraint first, in the transaction of the write, with a fingerprint of the request and the response. That transaction does not cover a call to another system: commit the key as "started" before the call and send the same key on, or a crash after the charge and before the commit charges again at the retry. Same key, other payload: 422. First request still running: wait for it or answer 409. State how long keys live. | Send five at once: one row. Run on PostgreSQL 16: "read, then insert" made five rows | IDEM (a draft: names may change); AIP-155 |
| 12 | Jobs: queue a job after the commit, or the worker may not find the row, and a rollback leaves the job behind. Laravel (`after_commit`) and Rails 8.1 (`enqueue_after_transaction_commit`) have this off by default. A crash after the commit loses the job: one that must run needs an outbox row written in the transaction, or a queue in the same database, where the enqueue belongs inside the transaction. | Read the setting. Run: `transaction.on_commit` in Django 6.1 drops the callback on rollback, and never fires inside `TestCase` without `captureOnCommitCallbacks(execute=True)` | DJ, LAR, RAILS |

## Schema change

| No | Rule | How to check | Source |
|---|---|---|---|
| 13 | Migration order: every step works with the old and the new code at once, because both run during a deploy. Drop a column: release code that ignores it, then drop. Rename or change a type: add, write both, backfill in batches, move reads, stop old writes, drop. | List the releases in the report | SM |
| 14 | Generated migration: read it. `makemigrations --noinput` does not ask about a rename: with a default or `null=True` on the field it writes "remove" plus "add", exits 0, and the data is lost. | Look for a remove next to an add. Run: Django 6.1 | none, only run |
| 15 | PostgreSQL locks: on a live table use `CREATE INDEX CONCURRENTLY`, outside a transaction. A constraint: first the old code stops writing rows that break it and the old rows are filled, then `NOT VALID`, then `VALIDATE` in a second step. Set `lock_timeout`: also a short `ALTER TABLE` waits behind a long query and blocks everyone after it. | Read the SQL of the tool. Run on 16: a plain `ADD CHECK` takes ACCESS EXCLUSIVE for the whole scan, `VALIDATE` does not; with a bad row left, `NOT VALID` already fails an update of another column of it | PG, SM |
| 16 | A failed concurrent build leaves an invalid index. A second try with `IF NOT EXISTS` succeeds and keeps the invalid one. Drop it with `DROP INDEX CONCURRENTLY`, then build again. | `SELECT indexrelid::regclass FROM pg_index WHERE NOT indisvalid`. Run: PostgreSQL 16 | PG |

## Loading

| No | Rule | How to check | Source |
|---|---|---|---|
| 17 | N+1: make lazy loading fail in tests. Rails `strict_loading`; Django `assertNumQueries`, from 6.1 also `fetch_mode(models.FETCH_RAISE)`; Laravel `Model::preventLazyLoading()`, which stays silent when the query returned one row. | A test with two or more rows. Run: Rails 8.1, Django 6.1, Laravel 13.48 | DJ, LAR, RAILS |

## Sources

All read on 2026-12-22. Codes of OWASP are references only; the sentences here are our own.

| Key | Source | Licence | Read at |
|---|---|---|---|
| AIP-n | [google.aip.dev](https://github.com/aip-dev/google.aip.dev) | CC BY 4.0 | b78e92a |
| RFC9110 | [http-core](https://github.com/httpwg/http-core) | IETF terms | bde37f6 |
| RFC9457 | [rfc7807bis](https://github.com/ietf-wg-httpapi/rfc7807bis) | IETF terms | ef2a6da |
| IDEM | [idempotency-key-header draft](https://github.com/ietf-wg-httpapi/idempotency) | IETF terms | 67864a2 |
| A6 | [gRPC client retries](https://github.com/grpc/proposal/blob/master/A6-client-retries.md) | Apache-2.0 | c4878b1 |
| ASVS | [OWASP ASVS 5.0.0](https://github.com/OWASP/ASVS) | CC BY-SA 4.0 | 55c2dab |
| API1, 3, 7 | [OWASP API Top 10 2023](https://github.com/OWASP/API-Security) | CC BY-SA 4.0 | 33cea37 |
| SM | [strong_migrations](https://github.com/ankane/strong_migrations) | MIT | 6556c57 |
| PG | [PostgreSQL docs, branch 16](https://github.com/postgres/postgres/tree/REL_16_STABLE/doc/src/sgml/ref) | PostgreSQL | f6fd386, 16.16 |
| DJ | [Django](https://github.com/django/django) | BSD-3-Clause | 75c3564, 6.1.4 |
| LAR | [Laravel docs](https://github.com/laravel/docs) | MIT | 91d3eac, 13.48.0 |
| RAILS | [Rails](https://github.com/rails/rails) | MIT | 8.1.4.1 |
