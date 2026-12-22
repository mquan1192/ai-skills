Checked with OpenJDK 21.0.13 and Error Prone 2.54.0 on Linux, 2026-12-22.

# Java: ten faults with Bad / Good pairs

A code such as `JAVA-CORE-02` names a rule of the pack: `q code rules java --code JAVA-CORE-02` prints it. "Found by" names the lint rule that reports the fault; `read` means that only a reader finds it. A project rule wins over this file. `javac` accepts every fault here, and most give a wrong result without an exception.

## Contents

1 `equals` of `BigDecimal` · 2 `==` of boxed numbers · 3 `int` product · 4 year of the week · 5 date that does not exist · 6 empty columns at the end · 7 lost exception of a task · 8 schedule that stops · 9 pool that does not grow · 10 XML that reads files

## Pairs

### 1. `JAVA-CORE-02`: `equals` of `BigDecimal` also compares the scale

```java
// Bad: false for 100.0 and 100.00
import java.math.BigDecimal;

class Invoice {
    static boolean paidInFull(BigDecimal paid, BigDecimal due) {
        return paid.equals(due);
    }
}
```

```java
// Good
import java.math.BigDecimal;

class Invoice {
    static boolean paidInFull(BigDecimal paid, BigDecimal due) {
        return paid.compareTo(due) == 0;
    }
}
```

A `HashSet` or a `HashMap` key uses `equals`, so a set keeps both amounts. Found by: Error Prone `BigDecimalEquals`.

### 2. `JAVA-CORE-01`: `==` on boxed numbers works in the test and fails in production

```java
// Bad: true up to 127, false from 128, because only small values are cached
class Orders {
    static boolean same(Long left, Long right) {
        return left == right;
    }
}
```

```java
// Good: also safe for null
import java.util.Objects;

class Orders {
    static boolean same(Long left, Long right) {
        return Objects.equals(left, right);
    }
}
```

Found by: Error Prone `BoxedPrimitiveEquality`.

### 3. `JAVA-CORE-04`: an `int` product wraps before it becomes `long`

```java
// Bad: 3,000,000 * 1,000 gives -1294967296
class Line {
    static long total(int unitPrice, int quantity) {
        return unitPrice * quantity;
    }
}
```

```java
// Good
class Line {
    static long total(int unitPrice, int quantity) {
        return (long) unitPrice * quantity;
    }
}
```

`Math.multiplyExact` throws instead of wrapping. Found by: Error Prone `IntLongMath`.

### 4. `JAVA-CORE-05`: `YYYY` is the year of the week

```java
// Bad: 31 December 2026 is written as 2027-12-31 under a US or Japanese locale
import java.time.LocalDate;
import java.time.format.DateTimeFormatter;

class Stamp {
    static String of(LocalDate day) {
        return DateTimeFormatter.ofPattern("YYYY-MM-dd").format(day);
    }
}
```

```java
// Good
import java.time.LocalDate;
import java.time.format.DateTimeFormatter;

class Stamp {
    static String of(LocalDate day) {
        return DateTimeFormatter.ofPattern("yyyy-MM-dd").format(day);
    }
}
```

Tests with other dates of the year pass. Found by: Error Prone `MisusedWeekYear`.

### 5. `JAVA-CORE-06`: a date that does not exist is accepted and changed

```java
// Bad: 2026/02/31 is read as 28 February
import java.time.LocalDate;
import java.time.format.DateTimeFormatter;

class DueDate {
    static LocalDate read(String text) {
        return LocalDate.parse(text, DateTimeFormatter.ofPattern("yyyy/MM/dd"));
    }
}
```

```java
// Good: DateTimeParseException
import java.time.LocalDate;
import java.time.format.DateTimeFormatter;
import java.time.format.ResolverStyle;

class DueDate {
    static LocalDate read(String text) {
        return LocalDate.parse(text,
                DateTimeFormatter.ofPattern("uuuu/MM/dd").withResolverStyle(ResolverStyle.STRICT));
    }
}
```

With `STRICT` the year letter is `uuuu`: `yyyy` then needs an era in the text, and every date fails. Found by: read.

### 6. `JAVA-CORE-13`: `split` drops empty columns at the end

```java
// Bad: 1 for "A1,,"
class Csv {
    static int columns(String line) {
        String[] cells = line.split(",");
        return cells.length;
    }
}
```

```java
// Good: 3
class Csv {
    static int columns(String line) {
        String[] cells = line.split(",", -1);
        return cells.length;
    }
}
```

Found by: Error Prone `StringSplitter`, which does not see `return line.split(",")`.

### 7. `JAVA-CONC-01`: `submit` puts the exception in a `Future` that nobody reads

```java
// Bad: the export fails and no log line appears
import java.util.concurrent.ExecutorService;

class Export {
    static void start(ExecutorService pool, Runnable job) {
        pool.submit(job);
    }
}
```

```java
// Good: the uncaught exception handler of the thread gets the failure
import java.util.concurrent.ExecutorService;

class Export {
    static void start(ExecutorService pool, Runnable job) {
        pool.execute(job);
    }
}
```

A `ScheduledThreadPoolExecutor` hides the failure in `execute` too: there, catch and log inside the task. When the caller can wait, keep the `Future` and call `get`. Found by: Error Prone `FutureReturnValueIgnored`.

### 8. `JAVA-CONC-02`: the first exception ends a schedule for good

```java
// Bad: one failed check, and the timer never calls it again
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;

class StockCheck {
    static void start(ScheduledExecutorService timer, Runnable check) {
        timer.scheduleAtFixedRate(check, 0, 10, TimeUnit.MILLISECONDS);
    }
}
```

```java
// Good
import java.lang.System.Logger.Level;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;

class StockCheck {
    static void start(ScheduledExecutorService timer, Runnable check) {
        timer.scheduleAtFixedRate(() -> {
            try {
                check.run();
            } catch (RuntimeException e) {
                System.getLogger("stock").log(Level.ERROR, "stock check failed", e);
            }
        }, 0, 10, TimeUnit.MILLISECONDS);
    }
}
```

Found by: read. Error Prone reports the unused return value in both versions, not this fault.

### 9. `JAVA-CONC-05`: a pool with an unbounded queue never grows

```java
// Bad: 2 threads, whatever the load; the maximum of 8 has no effect
import java.util.concurrent.*;

class Workers {
    static ThreadPoolExecutor open() {
        return new ThreadPoolExecutor(2, 8, 30, TimeUnit.SECONDS, new LinkedBlockingQueue<>());
    }
}
```

```java
// Good: a full queue adds threads, then the caller runs the task itself
import java.util.concurrent.*;

class Workers {
    static ThreadPoolExecutor open() {
        return new ThreadPoolExecutor(2, 8, 30, TimeUnit.SECONDS, new ArrayBlockingQueue<>(100),
                new ThreadPoolExecutor.CallerRunsPolicy());
    }
}
```

Without a policy a full pool throws `RejectedExecutionException`. Found by: Error Prone `ErroneousThreadPoolConstructorChecker`.

### 10. `JAVA-SEC-03`: a default XML parser reads files that the sender names

```java
// Bad: an external entity puts a private file of the server into the document
import java.io.InputStream;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Document;

class InvoiceXml {
    static Document read(InputStream upload) throws Exception {
        return DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(upload);
    }
}
```

```java
// Good: a document with a DOCTYPE is refused
import java.io.InputStream;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Document;

class InvoiceXml {
    static Document read(InputStream upload) throws Exception {
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        return factory.newDocumentBuilder().parse(upload);
    }
}
```

SAX takes the same feature; StAX needs `XMLInputFactory.SUPPORT_DTD` set to false. Found by: read; `q code lang-scan` lists the place.
