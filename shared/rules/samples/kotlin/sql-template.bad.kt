interface Db { fun query(sql: String, vararg args: Any): List<String> }

fun byCode(db: Db, code: String) = db.query("SELECT id FROM orders WHERE code = '$code'") // flagged

fun byName(db: Db, name: String) = db.query("select id from item where name like '%$name%'") // flagged

fun rename(db: Db, id: Long, form: Map<String, String>) =
    db.query("UPDATE item SET name = '${form["name"]}' WHERE id = ?", id) // flagged

fun remove(db: Db, ids: List<String>) {
    db.query("""DELETE FROM stock WHERE item_id IN (${ids.joinToString()})""") // flagged
}

fun addText(db: Db, code: String) = db.query("INSERT INTO stock (code) VALUES ('$code')") // flagged

fun pick(db: Db, cols: String, name: String) = db.query("SELECT $cols FROM orders WHERE name = '$name'") // flagged
