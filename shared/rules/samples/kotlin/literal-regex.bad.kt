fun words(line: String): List<String> = line.split("\\s+") // flagged

fun cells(line: String): List<String> = line.split("\\|", limit = 5) // flagged

fun digits(phone: String): String = phone.replace("[^0-9]", "") // flagged

fun oneSpace(name: String): String {
    return name
        .trim()
        .replace("\\s", " ") // flagged
}

fun parts(code: String): List<String> = code.split("[-_/]+") // flagged
