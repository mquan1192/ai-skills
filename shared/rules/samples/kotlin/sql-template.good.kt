interface Db { fun query(sql: String, vararg args: Any): List<String> }

const val TABLE = "orders"
const val OPEN = 1

// "SELECT id FROM orders WHERE code = '$code'" in a comment is not code
fun byCode(db: Db, code: String) = db.query("SELECT id FROM orders WHERE code = ?", code)

fun open(db: Db) = db.query("SELECT id FROM $TABLE WHERE state = $OPEN")

fun comment(db: Db, tableName: String) =
    db.query("SELECT remarks FROM information_schema.tables WHERE table_name = '$tableName'")

fun byIds(db: Db, ids: List<Long>): List<String> {
    val placeholders = ids.joinToString { "?" }
    return db.query("SELECT id FROM orders WHERE id IN ($placeholders)", *ids.toTypedArray())
}

fun sorted(db: Db, newest: Boolean): List<String> {
    val order = if (newest) "created DESC" else "created ASC"
    return db.query("SELECT id FROM orders WHERE state = ? ORDER BY $order", OPEN)
}

fun log(version: String) = println("Update found: version = $version, select a day = '$version'")

fun numbered(db: Db, code: String) = db.query("""SELECT id FROM orders WHERE code = ${'$'}1""", code)
