import java.io.*;
import java.math.BigDecimal;
import java.nio.charset.Charset;
import java.nio.file.*;
import java.sql.*;
import java.text.DateFormat;
import java.text.SimpleDateFormat;
import java.time.LocalDate;
import java.time.Period;
import java.time.format.DateTimeFormatter;
import java.util.*;
import java.util.concurrent.*;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Document;

// JAVA-CORE-01
class Core01 {
    static boolean sameOrder(Long left, Long right) {
        return left == right; // true up to 127, false from 128
    }
}

// JAVA-CORE-02
class Core02 {
    static boolean paidInFull(BigDecimal paid, BigDecimal due) {
        return paid.equals(due); // 100.0 is not 100.00
    }
}

// JAVA-CORE-03
class Core03 {
    static BigDecimal unitPrice(BigDecimal total, BigDecimal quantity) {
        return total.divide(quantity); // throws for 100 / 3
    }
}

// JAVA-CORE-04
class Core04 {
    static long lineTotal(int unitPrice, int quantity) {
        return unitPrice * quantity; // wraps before it becomes long
    }
}

// JAVA-CORE-05
class Core05 {
    static String stamp(LocalDate day) {
        return DateTimeFormatter.ofPattern("YYYY-MM-dd").format(day);
    }
}

// JAVA-CORE-06
class Core06 {
    private static final DateTimeFormatter INPUT = DateTimeFormatter.ofPattern("yyyy/MM/dd");

    static LocalDate dueDate(String text) {
        return LocalDate.parse(text, INPUT); // 2026/02/31 becomes 28 February
    }
}

// JAVA-CORE-07
class Core07 {
    static LocalDate businessDay() {
        return LocalDate.now(); // yesterday until 9:00 in Tokyo on a UTC server
    }
}

// JAVA-CORE-08
class Core08 {
    static List<LocalDate> dueDates(LocalDate first, int months) {
        List<LocalDate> dates = new ArrayList<>();
        LocalDate due = first;
        for (int i = 0; i < months; i++) {
            dates.add(due);
            due = due.plusMonths(1); // 31 January, 28 February, 28 March
        }
        return dates;
    }
}

// JAVA-CORE-09
class Core09 {
    static long daysOpen(LocalDate opened, LocalDate closed) {
        return Period.between(opened, closed).getDays(); // 0 after exactly one month
    }
}

// JAVA-CORE-10
class Core10 {
    static String shorten(String title, int max) {
        return title.length() <= max ? title : title.substring(0, max); // may cut a pair in half
    }
}

// JAVA-CORE-11
class Core11 {
    static String readName(byte[] field) {
        return new String(field); // charset of the machine
    }

    static byte[] exportName(String name) {
        return name.getBytes(Charset.forName("Shift_JIS")); // circled digits become '?'
    }
}

// JAVA-CORE-12
class Core12 {
    static String csvAmount(double amount) {
        return String.format("%.2f", amount); // 1234,50 under a Vietnamese locale
    }
}

// JAVA-CORE-13
class Core13 {
    static int columnCount(String line) {
        String[] columns = line.split(",");
        return columns.length; // 1 for "A1,,"
    }
}

// JAVA-CORE-14
class Core14 {
    static long lineCount(Path file) throws IOException {
        return Files.lines(file).count(); // the file stays open
    }
}

// JAVA-CONC-01
class Conc01 {
    static void export(ExecutorService pool, Runnable job) {
        pool.submit(job); // an exception ends in a Future that nobody reads
    }
}

// JAVA-CONC-02
class Conc02 {
    static ScheduledFuture<?> poll(ScheduledExecutorService timer, Runnable check) {
        return timer.scheduleAtFixedRate(check, 0, 10, TimeUnit.MILLISECONDS); // first failure ends it
    }
}

// JAVA-CONC-03
class Conc03 {
    static String next(BlockingQueue<String> tickets) {
        try {
            return tickets.take();
        } catch (InterruptedException e) {
            throw new IllegalStateException("no ticket", e); // the caller cannot see the interrupt
        }
    }
}

// JAVA-CONC-04
class Conc04 {
    private static final DateFormat DAY = new SimpleDateFormat("yyyy-MM-dd");

    static String format(int year, int month, int day) {
        return DAY.format(new GregorianCalendar(year, month - 1, day).getTime());
    }
}

// JAVA-CONC-05
class Conc05 {
    static ThreadPoolExecutor pool() {
        return new ThreadPoolExecutor(
                2, 8, 30, TimeUnit.SECONDS, new LinkedBlockingQueue<>()); // never passes 2 threads
    }
}

// JAVA-CONC-06
class Conc06 {
    static final ThreadLocal<String> USER = new ThreadLocal<>();

    static void handle(String user, Runnable work) {
        USER.set(user);
        work.run(); // the next task on this thread still sees the user
    }
}

// JAVA-SEC-01
class Sec01 {
    static ResultSet byCode(Connection db, String code) throws SQLException {
        String sql = "SELECT id FROM stock WHERE code = '" + code + "'";
        return db.prepareStatement(sql).executeQuery();
    }
}

// JAVA-SEC-02
class Sec02 {
    static Object readOrder(InputStream upload) throws IOException, ClassNotFoundException {
        try (ObjectInputStream in = new ObjectInputStream(upload)) {
            return in.readObject(); // the sender chooses the classes
        }
    }
}

// JAVA-SEC-03
class Sec03 {
    static Document invoice(InputStream upload) throws Exception {
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        return factory.newDocumentBuilder().parse(upload); // reads files named by the sender
    }
}

// JAVA-SEC-04
class Sec04 {
    static Path target(Path folder, String name) throws IOException {
        File file = new File(folder.toFile(), name);
        if (!file.getCanonicalPath().startsWith(folder.toFile().getCanonicalPath())) {
            throw new IOException("outside the folder"); // passes for "../orders-old/x"
        }
        return file.toPath();
    }
}
