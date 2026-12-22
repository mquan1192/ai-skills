import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.Stream;

class StockFiles {
    // Files.lines(file).count() leaves the file open.
    static long lines(Path file) throws IOException {
        try (Stream<String> lines = Files.lines(file)) {
            return lines.count();
        }
    }

    static List<Path> known(Path folder, Set<String> names) throws IOException {
        try (Stream<Path> files =
                Files.list(folder).filter(p -> names.stream().anyMatch(p.toString()::endsWith))) {
            return files.collect(Collectors.toList());
        }
    }

    static Stream<String> open(Path file) throws IOException {
        return Files.lines(file).filter(line -> !line.isEmpty()); // the caller closes it
    }

    static long all(Path file) throws IOException {
        String help = "Files.lines(file).count()";
        return help.length() + Files.readAllLines(file).stream().count();
    }
}
