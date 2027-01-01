//! Who uses a function in Java, Kotlin and PHP: packages, imports, base classes, and the type of the value in front.

use crate::support::{Fixture, git, list, q};
use qkb::brief;
use qkb::code::find;
use qkb::code::resolve::Resolver;
use qlib::pyjson;

const CONFIG: &str = r#"{"knowledge_paths": ["kb"], "source_paths": ["src"]}"#;

fn project(files: &[(&str, &str)]) -> Fixture {
    Fixture::files(&[&[("kb/a.md", "# Notes\nNothing about code.\n")], files].concat(), &pyjson::loads(CONFIG).unwrap())
}

/// `path:line tier` of every place that uses the symbol of this full name, without the folder.
fn uses(f: &Fixture, name: &str) -> Vec<String> {
    let r = Resolver::new(&f.store);
    let target = find::by_name(&r, name).unwrap().into_iter().find(|s| s.name == name).unwrap_or_else(|| panic!("{name}: no symbol"));
    let uses = r.uses(&[target]).unwrap();
    let file = |p: &str| p.rsplit('/').next().unwrap_or(p).to_owned();
    let mut out: Vec<String> = uses.lists.iter().flatten().map(|u| format!("{}:{} {:?}", file(&u.file.path), u.site.line, u.tier)).collect();
    out.sort();
    out
}

const ORDER: &str = "package shop.model;\n\npublic class Order extends Base {\n    public static final int MAX = 3;\n    private Store store;\n\n    public Order(int id) {\n        store = new Store();\n    }\n\n    public Line first() {\n        return store.load(1);\n    }\n\n    public int total() {\n        return first().price() + size();\n    }\n\n    public static Order of(int id) {\n        return new Order(id);\n    }\n\n    public static class Line {\n        public int price() {\n            return 1;\n        }\n    }\n}\n";
const BASE: &str = "package shop.model;\n\npublic abstract class Base {\n    public int size() {\n        return 0;\n    }\n}\n";
const STORE: &str = "package shop.model;\n\nclass Store {\n    Order.Line load(int id) {\n        return null;\n    }\n}\n";

#[test]
fn java_calls() {
    let main = "package shop.app;\n\nimport java.util.List;\nimport shop.model.Order;\nimport static shop.model.Order.of;\n\nclass Main {\n    int run(List<Order> all, Order given) {\n        Order o = new Order(1);\n        Order.Line line = o.first();\n        line.price();\n        of(2).total();\n        given.size();\n        for (Order x : all) {\n            x.total();\n        }\n        all.size();\n        return given.first().price();\n    }\n}\n";
    let f = project(&[("src/shop/model/Order.java", ORDER), ("src/shop/model/Base.java", BASE), ("src/shop/model/Store.java", STORE), ("src/shop/app/Main.java", main)]);
    // a class of the same package needs no import
    assert_eq!(uses(&f, "Store.load"), ["Order.java:12 Sure"]);
    // the result type of a function, a nested type, a static import
    assert_eq!(uses(&f, "Order.Line.price"), ["Main.java:11 Sure", "Main.java:18 Sure", "Order.java:16 Sure"]);
    assert_eq!(uses(&f, "Order.of"), ["Main.java:12 Sure"]);
    assert_eq!(uses(&f, "Order.total"), ["Main.java:12 Likely", "Main.java:15 Sure"]);
    // a function of the class above; `all.size()` is one of the library
    assert_eq!(uses(&f, "Base.size"), ["Main.java:13 Sure", "Order.java:16 Sure"]);
}

/// Two classes of one name: the import says which one is meant.
#[test]
fn a_java_import_decides_between_two_classes_of_one_name() {
    let store = |p: &str| format!("package {p};\n\npublic class Store {{\n    public void save() {{}}\n}}\n");
    let user = |p: &str| format!("package app;\n\nimport {p}.Store;\n\nclass U{p} {{\n    void run(Store s) {{\n        s.save();\n    }}\n}}\n");
    let f = project(&[("src/a/Store.java", &store("a")), ("src/b/Store.java", &store("b")), ("src/app/Ua.java", &user("a")), ("src/app/Ub.java", &user("b"))]);
    let r = Resolver::new(&f.store);
    for (path, own) in [("src/a/Store.java", "src/app/Ua.java"), ("src/b/Store.java", "src/app/Ub.java")] {
        let target = find::by_name(&r, "Store.save").unwrap().into_iter().find(|s| s.file.path == path).unwrap();
        let found: Vec<String> = r.uses(&[target]).unwrap().lists.iter().flatten().map(|u| u.file.path.clone()).collect();
        assert_eq!(found, [own]);
    }
}

/// A class above with the function itself comes before an interface that only names it, also when the interface is nearer.
#[test]
fn the_function_of_a_class_above_comes_before_the_one_of_an_interface() {
    let f = project(&[
        ("src/a/Named.java", "package a;\n\npublic interface Named {\n    void rename(String x);\n}\n"),
        ("src/a/Top.java", "package a;\n\npublic class Top {\n    public void rename(String x) {}\n}\n"),
        ("src/a/Middle.java", "package a;\n\npublic class Middle extends Top {}\n"),
        ("src/a/Item.java", "package a;\n\npublic class Item extends Middle implements Named {\n    void run() {\n        this.rename(\"x\");\n    }\n}\n"),
    ]);
    assert_eq!(uses(&f, "Top.rename"), ["Item.java:5 Sure"]);
    assert_eq!(uses(&f, "Named.rename"), Vec::<String>::new());
}

/// Kotlin was measured too, and was not right often enough to say "sure".
#[test]
fn kotlin_calls_are_likely_at_most() {
    let order = "package shop\n\nclass Order(val id: Int) {\n    fun first(): Line = Line()\n\n    companion object {\n        fun of(id: Int) = Order(id)\n    }\n}\n\nclass Line {\n    fun price() = 1\n}\n\nfun Order.label(): String = \"x\"\n\nfun open(id: Int): Order = Order(id)\n";
    let main = "package app\n\nimport shop.Order\nimport shop.label\nimport shop.open as openOrder\n\nfun run(given: Order) {\n    given.first().price()\n    given.label()\n    openOrder(1)\n    Order.of(2)\n    java.io.File(\"a\").first()\n}\n";
    let f = project(&[("src/shop/Order.kt", order), ("src/app/Main.kt", main)]);
    assert_eq!(uses(&f, "Order.first"), ["Main.kt:8 Likely"]);
    assert_eq!(uses(&f, "Line.price"), ["Main.kt:8 Likely"]);
    assert_eq!(uses(&f, "Order.label"), ["Main.kt:9 Likely"]);
    assert_eq!(uses(&f, "open"), ["Main.kt:10 Likely"]);
}

/// Java and Kotlin of one project call each other.
#[test]
fn java_and_kotlin_see_each_other() {
    let f = project(&[
        ("src/a/Order.java", "package a;\n\npublic class Order {\n    public int total() {\n        return 1;\n    }\n}\n"),
        ("src/a/Shop.kt", "package a\n\nclass Shop {\n    fun run(o: Order) = o.total()\n}\n"),
        ("src/a/Main.java", "package a;\n\nclass Main {\n    void go(Shop s) {\n        s.run(null);\n    }\n}\n"),
    ]);
    assert_eq!(uses(&f, "Order.total"), ["Shop.kt:4 Likely"]);
    assert_eq!(uses(&f, "Shop.run"), ["Main.java:5 Sure"]);
}

#[test]
fn php_calls() {
    let order = "<?php\nnamespace Shop\\Model;\n\nuse Shop\\Tools\\Labels;\n\nclass Order extends Base\n{\n    use Labels;\n\n    private Store $store;\n\n    /** @var Line[] */\n    private $lines;\n\n    /** @return Line */\n    public function first()\n    {\n        return $this->store->load(1);\n    }\n\n    public function total(): int\n    {\n        foreach ($this->lines as $line) {\n            $line->price();\n        }\n        return $this->first()->price() + $this->size() + strlen($this->label());\n    }\n\n    public static function of(int $id): static\n    {\n        return new static($id);\n    }\n}\n";
    let base = "<?php\nnamespace Shop\\Model;\n\nabstract class Base\n{\n    public function size(): int\n    {\n        return 0;\n    }\n}\n";
    let more = "<?php\nnamespace Shop\\Model;\n\nclass Store\n{\n    public function load(int $id): Line\n    {\n        return new Line();\n    }\n}\n\nclass Line\n{\n    public function price(): int\n    {\n        return 1;\n    }\n}\n";
    let labels = "<?php\nnamespace Shop\\Tools;\n\ntrait Labels\n{\n    public function label(): string\n    {\n        return clean('x');\n    }\n}\n\nfunction clean(string $x): string\n{\n    return $x;\n}\n";
    let main = "<?php\nnamespace App;\n\nuse Shop\\Model\\Order as Sale;\nuse function Shop\\Tools\\clean;\n\n$o = Sale::of(1);\n$o->total();\nclean('a');\n\\Shop\\Tools\\clean('b');\necho \"{$o->size()}\";\n";
    let f = project(&[("src/Model/Order.php", order), ("src/Model/Base.php", base), ("src/Model/more.php", more), ("src/Tools/labels.php", labels), ("src/main.php", main)]);
    assert_eq!(uses(&f, "Store::load"), ["Order.php:18 Sure"]);
    assert_eq!(uses(&f, "Order::of"), ["main.php:7 Sure"]);
    assert_eq!(uses(&f, "Order::total"), ["main.php:8 Sure"]);
    assert_eq!(uses(&f, "Labels::label"), ["Order.php:26 Sure"]);
    assert_eq!(uses(&f, "clean"), ["labels.php:8 Sure", "main.php:10 Sure", "main.php:9 Sure"]);
    assert!(uses(&f, "Line::price").contains(&"Order.php:26 Sure".to_owned()), "{:?}", uses(&f, "Line::price"));
}

/// The same name in two namespaces: what is written in front of it, or the `use` of the file, decides.
#[test]
fn a_php_name_is_looked_up_as_it_is_written() {
    let lib = |n: &str| format!("<?php\nnamespace {n};\n\nfunction clean($x) {{}}\n\nclass Order\n{{\n    public function go() {{}}\n}}\n");
    let main = "<?php\nnamespace App;\n\nuse A\\Order as Sale;\nuse A\\Tools as T;\n\nclass Order extends \\B\\Order\n{\n    private \\B\\Order $b;\n\n    function run()\n    {\n        $s = new Sale();\n        $s->go();\n        $this->b->go();\n        (new \\B\\Order())->go();\n        T\\clean(1);\n        \\B\\clean(2);\n        \\strlen('x');\n    }\n}\n";
    let f = project(&[("src/a.php", &lib("A")), ("src/b.php", &lib("B")), ("src/t.php", &lib("A\\Tools")), ("src/main.php", main), ("src/own.php", "<?php\nfunction strlen($x) {}\n")]);
    let r = Resolver::new(&f.store);
    let of = |name: &str, path: &str| -> Vec<i64> {
        let target = find::by_name(&r, name).unwrap().into_iter().find(|s| s.name == name && s.file.path == path).unwrap();
        r.uses(&[target]).unwrap().lists.iter().flatten().filter(|u| u.file.path == "src/main.php").map(|u| u.site.line).collect()
    };
    assert_eq!((of("Order::go", "src/a.php"), of("Order::go", "src/b.php")), (vec![14], vec![15, 16]));
    assert_eq!((of("clean", "src/t.php"), of("clean", "src/b.php"), of("clean", "src/a.php")), (vec![17], vec![18], vec![]));
    assert_eq!((of("Order", "src/a.php").contains(&13), of("Order", "src/b.php").contains(&16)), (true, true));
    assert_eq!(of("strlen", "src/own.php"), [19]);
}

/// A page of a web framework is no code of the index, but it names the functions that it calls.
#[test]
fn templates_of_the_new_languages_are_searched_for_the_word() {
    let f = project(&[
        ("src/Order.php", "<?php\nclass Order\n{\n    public function shortLabel(): string\n    {\n        return 'x';\n    }\n}\n"),
        ("src/order.twig", "<b>{{ order.shortLabel }}</b>\n"),
        ("src/Item.java", "class Item {\n    String itemLabel() {\n        return \"x\";\n    }\n}\n"),
        ("src/item.jsp", "<b><%= item.itemLabel() %></b>\n"),
    ]);
    for (name, page) in [("Order::shortLabel", "src/order.twig"), ("Item.itemLabel", "src/item.jsp")] {
        let (code, out, _) = q(&f.root, &["brief", name]);
        assert!(code == 0 && out.contains(page), "{out}");
    }
}

#[test]
fn a_diff_of_java_kotlin_and_php_names_the_functions() {
    let files = [
        ("src/A.java", "class A {\n    int one(int x) {\n        return x;\n    }\n\n    int two() {\n        return one(1);\n    }\n}\n"),
        ("src/b.kt", "class B {\n    fun one(x: Int) = x\n\n    fun two() = one(1)\n}\n"),
        ("src/c.php", "<?php\nclass C\n{\n    function one($x) { return $x; }\n\n    function two() { return $this->one(1); }\n}\n"),
    ];
    let f = project(&files);
    git(&f.root, &["init", "-q"]);
    git(&f.root, &["add", "-A"]);
    git(&f.root, &["commit", "-qm", "one"]);
    f.write("src/A.java", &files[0].1.replace("one(int x)", "one(int x, int y)"));
    f.write("src/b.kt", &files[1].1.replace("one(x: Int)", "one(x: Int, y: Int)"));
    f.write("src/c.php", &files[2].1.replace("one($x)", "one($x, $y)"));
    f.update();
    let b = brief::changed::brief(&f.store, "HEAD").unwrap();
    let mut found: Vec<(&str, &str, i64)> = list(&b["changes"]).iter().map(|c| (c["name"].as_str().unwrap(), c["state"].as_str().unwrap(), c["in_change"]["places"].as_i64().unwrap())).collect();
    found.sort_unstable();
    assert_eq!(found, [("A.one", "signature", 1), ("B.one", "signature", 1), ("C::one", "signature", 1)]);
}
