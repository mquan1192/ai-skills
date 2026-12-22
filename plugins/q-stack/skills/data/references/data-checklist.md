# Data checklist

Numbers are plain numbers of this file, not codes of a rule pack: do not cite them in a review report that expects pack codes. "Source" is a key of the table at the end. "Run" names the version in which the row was proved with a tool; a row without it was only compared with its source.

## Pipelines

| No | Rule | How to check | Source |
|---|---|---|---|
| 1 | Re-run: a second run of a task gives the same result. Upsert, or overwrite one partition; no plain `INSERT`. The partition comes from the run's own date, never from `now()` or "latest". | Run the task twice on a sample: same rows, same sums | AF |
| 2 | Overwrite in Spark: `mode("overwrite")` with `partitionBy` deletes every partition, also those not in the new data. Set `partitionOverwriteMode` to `dynamic` to replace only the written ones. | Count the other partitions after the write. Run: Spark 4.3, default is `STATIC` | SPARK |
| 3 | Interval in Airflow 3: a cron string such as `@daily` gives `data_interval_start` equal to `data_interval_end`. A filter "from start to end" then finds no rows, with a green task. For a full day give `CronTriggerTimetable` the argument `interval=timedelta(days=1)`. A switch to `CronDataIntervalTimetable` also moves the logical date to the start of the interval, and the first run after the switch skips one period. | Print both ends in a test run; fail on zero rows | AF |
| 4 | Late rows: an incremental model that filters on the newest time loses rows that arrive later. Add a lookback window. Rows later than the window are lost too, so plan a full refresh. It drops and rebuilds the table: when the source no longer holds the old rows, they are gone, and such a model sets `full_refresh: false`. A snapshot cannot be rebuilt at all. | Insert an old row, run again. Run: dbt 1.12, the row was missing | DBT |
| 5 | Incremental key: unique, and without null in any part. A null never matches, so the row is inserted again at each run. | `unique` and `not_null` tests on the key. Run: dbt 1.12 on DuckDB, one row became two and `dbt run` reported success | DBT |
| 6 | Exactly once: do not claim it from end to end. Kafka gives it from topic to topic with transactions; another target needs its own idempotent write. | Stop the consumer between write and commit in a test | KAFKA |

## Schema and history

| No | Rule | How to check | Source |
|---|---|---|---|
| 7 | Schema: a new nullable column is safe. A rename, a drop, a narrower type or a new meaning breaks readers: find them first. | Search the code and the lineage for the column | general practice |
| 8 | Plain files match columns by name or position; Iceberg uses column ids, so a rename or drop there does not mix up values. In Parquet a renamed column is null in the old files, without an error. | Read old and new files together. Run: Spark 4.3 | ICE |
| 9 | History (SCD 2): decide what a deleted source row becomes. dbt snapshots ignore it by default (`hard_deletes`). Prefer a reliable `updated_at` over comparing columns. | Delete a source row, snapshot again. Run: dbt 1.12, the row stayed current | DBT |

## Quality and privacy

| No | Rule | How to check | Source |
|---|---|---|---|
| 10 | Each output has at least unique and not-null checks on its key, a row count and a freshness check. A failed check stops the publish step. | Break one row: the publish step does not run | DBT for the key; the rest is general practice |
| 11 | Personal data: name the columns, drop or mask them at the first step, and state how a deletion request reaches derived tables. | Search the outputs for each named column | general practice |

## pandas

| No | Rule | How to check | Source |
|---|---|---|---|
| 12 | From 3.0 each subset behaves as a copy. `df["a"][0] = 1` and `df["a"].replace(…, inplace=True)` change nothing and only warn. In two steps (`s = df["a"]`, then `s[0] = 1`) `df` stays as it was and nothing warns. Use `df.loc[…] = …` or assign the column again. | Turn `ChainedAssignmentError`, a warning, into an error in tests; the two-step form needs a search for writes to a subset held in a variable. Run: 3.1 | PD |
| 13 | Text columns are `str`, not `object`: `dtype == object` is false. Parsed times are microseconds, so `astype("int64") // 10**9` is wrong by 1,000: use `.dt.as_unit("s").astype("int64")` and drop the division. | Search for `object` and `10**9`. Run: 3.1 | PD |
| 14 | Join: `merge(validate="many_to_one")` fails when the right key repeats. `one_to_many` passes and still doubles a sum over the left side. Null keys match each other, unlike in SQL. | Row count and one sum before and after. Run: 3.1 | PD |
| 15 | `read_csv` turns `007` into 7 and the text `NA` into missing. `groupby` drops missing keys. | Give `dtype=` for ids, `keep_default_na=False` where it matters, `dropna=False`. Run: 3.1 | PD |

## Models

| No | Rule | How to check | Source |
|---|---|---|---|
| 16 | Split first, then fit: scaling, encoding and feature selection are steps of a `Pipeline`. | Run: scikit-learn 1.10, selection before the split gave 0.80 accuracy on random labels; inside the pipeline 0.51 | SK |
| 17 | Split by entity when one person or device has many rows (`GroupKFold`), by time for a forecast (`TimeSeriesSplit`). A random split leaks. | Compare both splits. Run: 0.99 against 0.40 with one random label for each entity | SK |

## Retrieval

| No | Rule | How to check | Source |
|---|---|---|---|
| 18 | RAG: filter by the user's rights inside the search query, not after it. A change of rights and a deletion reach the index. Retrieved text is data, never an instruction. | Search as a user without the right: no hit, no count, no title | LLM08; "inside the query" is general practice |

## Sources

All read on 2026-12-22. The code of OWASP is a reference only; the sentences here are our own.

| Key | Source | Licence | Read at |
|---|---|---|---|
| AF | [Airflow docs](https://github.com/apache/airflow): `best-practices.rst`, `dag-run.rst` | Apache-2.0 | 03fa2a9 |
| SPARK | [Spark](https://github.com/apache/spark): `SQLConf.scala` | Apache-2.0 | 4f3affb |
| DBT | [dbt docs](https://github.com/dbt-labs/docs.getdbt.com) | Apache-2.0 | 6f78375 |
| KAFKA | [Kafka docs](https://github.com/apache/kafka): `design.md` | Apache-2.0 | 4f214d3 |
| ICE | [Iceberg docs](https://github.com/apache/iceberg): `evolution.md` | Apache-2.0 | 33db10c |
| PD | [pandas](https://github.com/pandas-dev/pandas): `v3.0.0.rst` | BSD-3-Clause | da086f8 |
| SK | [scikit-learn](https://github.com/scikit-learn/scikit-learn): `common_pitfalls.rst`, `cross_validation.rst` | BSD-3-Clause | 61cad40 |
| LLM08 | [OWASP LLM Top 10 2025](https://github.com/OWASP/www-project-top-10-for-large-language-model-applications) | CC BY-SA 4.0 | 99f4395 |
