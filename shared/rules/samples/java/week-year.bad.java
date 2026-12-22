import java.text.SimpleDateFormat;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeFormatterBuilder;

class InvoiceDates {
    static final DateTimeFormatter DAY = DateTimeFormatter.ofPattern("YYYY-MM-dd"); // flagged
    static final DateTimeFormatter MONTH = DateTimeFormatter.ofPattern("MM/YYYY"); // flagged
    static final DateTimeFormatter KANJI =
            DateTimeFormatter.ofPattern(
                    "YYYY'/'M'/'d"); // flagged

    static SimpleDateFormat legacy() {
        return new SimpleDateFormat("YYYYMMdd HH:mm:ss"); // flagged
    }

    static DateTimeFormatter built() {
        return new DateTimeFormatterBuilder().appendPattern("dd.MM.YYYY").toFormatter(); // flagged
    }
}
