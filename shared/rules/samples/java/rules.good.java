import java.io.*;
import java.math.BigDecimal;
import java.math.RoundingMode;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.sql.*;
import java.time.LocalDate;
import java.time.ZoneId;
import java.time.format.DateTimeFormatter;
import java.time.format.ResolverStyle;
import java.time.temporal.ChronoUnit;
import java.util.*;
import java.util.concurrent.*;
import java.util.stream.Stream;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Document;

// JAVA-CORE-01
class Core01 {
    static boolean sameOrder(Long left, Long right) {
        return Objects.equals(left, right);
    }
}

// JAVA-CORE-02
class Core02 {
    static boolean paidInFull(BigDecimal paid, BigDecimal due) {
        return paid.compareTo(due) == 0;
    }
}

// JAVA-CORE-03
class Core03 {
    static BigDecimal unitPrice(BigDecimal total, BigDecimal quantity) {
        return total.divide(quantity, 2, RoundingMode.HALF_UP);
    }
}

// JAVA-CORE-04
class Core04 {
    static long lineTotal(int unitPrice, int quantity) {
        return (long) unitPrice * quantity;
    }
}

// JAVA-CORE-05
class Core05 {
    static String stamp(LocalDate day) {
        return DateTimeFormatter.ofPattern("yyyy-MM-dd").format(day);
    }
}

// JAVA-CORE-06
class Core06 {
    private static final DateTimeFormatter INPUT =
            DateTimeFormatter.ofPattern("uuuu/MM/dd").withResolverStyle(ResolverStyle.STRICT);

    static LocalDate dueDate(String text) {
        return LocalDate.parse(text, INPUT); // DateTimeParseException for 2026/02/31
    }
}

// JAVA-CORE-07
class Core07 {
    private static final ZoneId SHOP = ZoneId.of("Asia/Tokyo");

    static LocalDate businessDay() {
        return LocalDate.now(SHOP);
    }
}

// JAVA-CORE-08
class Core08 {
    static List<LocalDate> dueDates(LocalDate first, int months) {
        List<LocalDate> dates = new ArrayList<>();
        for (int i = 0; i < months; i++) {
            dates.add(first.plusMonths(i));
        }
        return dates;
    }
}

// JAVA-CORE-09
class Core09 {
    static long daysOpen(LocalDate opened, LocalDate closed) {
        return ChronoUnit.DAYS.between(opened, closed);
    }
}

// JAVA-CORE-10
class Core10 {
    static String shorten(String title, int max) {
        String text = java.text.Normalizer.normalize(title, java.text.Normalizer.Form.NFC);
        return text.codePointCount(0, text.length()) <= max
                ? text
                : text.substring(0, text.offsetByCodePoints(0, max));
    }
}

// JAVA-CORE-11
class Core11 {
    static String readName(byte[] field) {
        return new String(field, StandardCharsets.UTF_8);
    }

    static byte[] exportName(String name) {
        return name.getBytes(Charset.forName("windows-31j"));
    }
}

// JAVA-CORE-12
class Core12 {
    static String csvAmount(double amount) {
        return String.format(Locale.ROOT, "%.2f", amount);
    }
}

// JAVA-CORE-13
class Core13 {
    static int columnCount(String line) {
        String[] columns = line.split(",", -1);
        return columns.length;
    }
}

// JAVA-CORE-14
class Core14 {
    static long lineCount(Path file) throws IOException {
        try (Stream<String> lines = Files.lines(file)) {
            return lines.count();
        }
    }
}

// JAVA-CONC-01
class Conc01 {
    static void export(ExecutorService pool, Runnable job) {
        pool.execute(job); // a failure reaches the uncaught exception handler
    }
}

// JAVA-CONC-02
class Conc02 {
    static ScheduledFuture<?> poll(ScheduledExecutorService timer, Runnable check) {
        Runnable guarded = () -> {
            try {
                check.run();
            } catch (RuntimeException e) {
                java.util.logging.Logger.getLogger("poll").log(java.util.logging.Level.SEVERE, "check failed", e);
            }
        };
        return timer.scheduleAtFixedRate(guarded, 0, 10, TimeUnit.MILLISECONDS);
    }
}

// JAVA-CONC-03
class Conc03 {
    static String next(BlockingQueue<String> tickets) {
        try {
            return tickets.take();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException("no ticket", e);
        }
    }
}

// JAVA-CONC-04
class Conc04 {
    private static final DateTimeFormatter DAY = DateTimeFormatter.ofPattern("yyyy-MM-dd");

    static String format(int year, int month, int day) {
        return DAY.format(LocalDate.of(year, month, day));
    }
}

// JAVA-CONC-05
class Conc05 {
    static ThreadPoolExecutor pool() {
        return new ThreadPoolExecutor(
                2, 8, 30, TimeUnit.SECONDS, new ArrayBlockingQueue<>(4),
                new ThreadPoolExecutor.CallerRunsPolicy());
    }
}

// JAVA-CONC-06
class Conc06 {
    static final ThreadLocal<String> USER = new ThreadLocal<>();

    static void handle(String user, Runnable work) {
        USER.set(user);
        try {
            work.run();
        } finally {
            USER.remove();
        }
    }
}

// JAVA-SEC-01
class Sec01 {
    static ResultSet byCode(Connection db, String code) throws SQLException {
        PreparedStatement query = db.prepareStatement("SELECT id FROM stock WHERE code = ?");
        query.setString(1, code);
        return query.executeQuery();
    }
}

// JAVA-SEC-02
class Sec02 {
    static Object readOrder(InputStream upload) throws IOException, ClassNotFoundException {
        try (DataInputStream in = new DataInputStream(upload)) {
            return in.readUTF() + ":" + in.readInt(); // only the fields that are expected
        }
    }
}

// JAVA-SEC-03
class Sec03 {
    static Document invoice(InputStream upload) throws Exception {
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        return factory.newDocumentBuilder().parse(upload);
    }
}

// JAVA-SEC-04
class Sec04 {
    static Path target(Path folder, String name) throws IOException {
        Path base = folder.toAbsolutePath().normalize();
        Path file = base.resolve(name).normalize();
        if (!file.startsWith(base)) {
            throw new IOException("outside the folder");
        }
        return file;
    }
}
