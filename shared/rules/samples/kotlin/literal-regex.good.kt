// line.split("\\s+") in a comment is not code
val spaces = Regex("\\s+")
const val HINT = "write split(Regex) and not split(text)"

fun words(line: String): List<String> = line.split(spaces)

fun wordsToo(line: String): List<String> = line.split("\\s+".toRegex())

fun wordsAgain(line: String): List<String> = line.split(Regex("[^a-z]+"))

fun cells(line: String): List<String> = line.split("|", limit = 5)

fun pathParts(path: String): List<String> = path.split("\\")

fun lineBreaks(text: String): String = text.replace("\\n", "\n").replace("\\.", ".")

fun label(text: String, item: String): String = text.replace("[item]", item)

fun isPattern(text: String): Boolean = text.contains("\\d+")

fun slashes(path: String): String = path.replace("\\src\\", "/src/")
