pub fn port(text: &str) -> u16 {
    text.trim().parse().unwrap()
}
