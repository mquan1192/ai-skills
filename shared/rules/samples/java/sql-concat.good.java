import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.SQLException;

class StockQueries {
    private static final String TABLE = "stock";
    private static final int OPEN = 1;

    // "SELECT * FROM stock WHERE id = " + id is open to injection.
    static PreparedStatement byId(Connection db, String id) throws SQLException {
        PreparedStatement query =
                db.prepareStatement("SELECT * FROM " + TABLE + " WHERE id = ?" + " AND name = ?");
        query.setString(1, id);
        return query;
    }

    static String open() {
        return "SELECT id FROM stock WHERE state = " + OPEN;
    }

    static String count() {
        return String.format("SELECT id FROM stock WHERE state = %d", OPEN);
    }

    static String joined() {
        return "SELECT id FROM stock WHERE state = " + "1";
    }

    static String anyOf(int size) {
        String marks = String.join(",", java.util.Collections.nCopies(size, "?"));
        return "SELECT id FROM stock WHERE id IN (" + marks + ")";
    }

    static String message(String start, String end) {
        return "start and end = " + start + ", " + end + "; where = " + end + "; update = " + start;
    }
}
