import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.stream.Collectors;

class StockFiles {
    static long lines(Path file) throws IOException {
        return Files.lines(file).count(); // flagged
    }

    static List<String> codes(Path file) throws IOException {
        return Files.lines(file, StandardCharsets.UTF_8) // flagged
                .map(String::trim)
                .filter(line -> !line.isEmpty())
                .collect(Collectors.toList());
    }

    static void print(Path folder) throws IOException {
        Files.list(folder).forEach(System.out::println); // flagged
        Files.walk(folder.resolve("a").resolve("b(")).sorted().forEach(System.out::println); // flagged
        boolean any = Files.find(folder, 3, (p, a) -> a.isRegularFile()).findAny().isPresent(); // flagged
        System.out.println(any);
    }
}
