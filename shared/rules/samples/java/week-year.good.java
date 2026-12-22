import java.text.SimpleDateFormat;
import java.time.format.DateTimeFormatter;

class InvoiceDates {
    // ofPattern("YYYY-MM-dd") would print the week-based year.
    static final DateTimeFormatter DAY = DateTimeFormatter.ofPattern("uuuu-MM-dd");
    static final DateTimeFormatter WEEK = DateTimeFormatter.ofPattern("YYYY-'W'ww");
    static final DateTimeFormatter WEEK_FIRST = DateTimeFormatter.ofPattern("ww/YYYY");
    static final DateTimeFormatter LABEL = DateTimeFormatter.ofPattern("'Year' yyyy");
    static final DateTimeFormatter WEEK_YEAR = DateTimeFormatter.ofPattern("YYYY");
    static final String HELP = "Write the date as YYYY-MM-DD";

    static SimpleDateFormat legacy() {
        return new SimpleDateFormat("yyyyMMdd");
    }

    static String message() {
        return "call ofPattern(YYYY) only with a week";
    }
}
