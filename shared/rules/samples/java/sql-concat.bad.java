import java.sql.Connection;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;

class StockQueries {
    static ResultSet byId(Statement st, String id) throws SQLException {
        return st.executeQuery("SELECT * FROM stock WHERE id = " + id); // flagged
    }

    static ResultSet search(Statement st, String code, String name) throws SQLException {
        String sql = "select id from stock where code = '" + code + "'" // flagged
                + " and name like '%" + name + "%'"; // flagged
        return st.executeQuery(sql);
    }

    static int rename(Connection db, String name) throws SQLException {
        return db.prepareStatement("UPDATE stock SET name = '" + name + "'").executeUpdate(); // flagged
    }

    static String insert(String code) {
        return "INSERT INTO stock (code) VALUES ('" + code + "')"; // flagged
    }

    static String formatted(String code) {
        return String.format("DELETE FROM stock WHERE code = '%s'", code); // flagged
    }
}
