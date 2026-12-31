//! Calls that are easy to lose or to give to the wrong function: each test is a fault that a review of the reader found.

use crate::support::{Fixture, git, q};
use qkb::code::find;
use qkb::code::resolve::Resolver;
use qlib::pyjson;
use std::fs;

const CONFIG: &str = r#"{"knowledge_paths": ["kb"], "source_paths": ["src", "crates"]}"#;

fn project(files: &[(&str, &str)]) -> Fixture {
    Fixture::files(&[&[("kb/a.md", "# Notes\nNothing about code.\n")], files].concat(), &pyjson::loads(CONFIG).unwrap())
}

fn committed(files: &[(&str, &str)]) -> Fixture {
    let f = project(files);
    git(&f.root, &["init", "-q"]);
    git(&f.root, &["add", "-A"]);
    git(&f.root, &["commit", "-qm", "one"]);
    f
}

fn text(f: &Fixture, args: &[&str]) -> String {
    let (code, out, err) = q(&f.root, args);
    assert_eq!(code, 0, "{args:?}: {out}{err}");
    out
}

/// `file:line tier` of every user of the symbol of this full name.
fn uses(f: &Fixture, name: &str) -> Vec<String> {
    let r = Resolver::new(&f.store);
    let target = find::by_name(&r, name).unwrap().into_iter().find(|s| s.name == name).unwrap_or_else(|| panic!("{name}: no symbol"));
    let file = |p: &str| p.rsplit('/').next().unwrap_or(p).to_owned();
    let mut out: Vec<String> = r.uses(&[target]).unwrap().lists.iter().flatten().map(|u| format!("{}:{} {:?}", file(&u.file.path), u.site.line, u.tier)).collect();
    out.sort();
    out
}

/// How many places share only the name.
fn unclear(f: &Fixture, name: &str) -> i64 {
    let r = Resolver::new(&f.store);
    let target = find::by_name(&r, name).unwrap().into_iter().find(|s| s.name == name).unwrap();
    r.uses(&[target]).unwrap().same_name.values().map(|x| x.1).sum()
}

const NONE: [&str; 0] = [];

#[test]
fn a_kotlin_file_can_begin_with_an_annotation() {
    for head in ["@file:Suppress(\"unused\")\n\n", "@file:JvmName(\"Orders\")\n@file:OptIn(\n    A::class,\n    B::class,\n)\n\n", "@file:[JvmName(\"X\") Suppress(\"unused\")]\n"] {
        let f = project(&[
            ("src/shop/orders.kt", &format!("{head}package shop\n\nclass Order {{\n    fun pay() {{}}\n}}\n\nfun openShop() {{}}\n")),
            ("src/app/main.kt", "package app\n\nimport shop.Order\nimport shop.openShop\n\nfun run(o: Order) {\n    openShop()\n    o.pay()\n}\n"),
        ]);
        assert_eq!(uses(&f, "Order.pay"), ["main.kt:8 Likely"], "{head}");
        assert_eq!(uses(&f, "openShop"), ["main.kt:7 Likely"], "{head}");
    }
}

/// The type inside a `List` or `Optional` is not known: the place is counted, and never left out without a word.
#[test]
fn a_call_on_what_a_library_type_gives_is_counted() {
    let f = project(&[
        ("src/a/Order.java", "package a;\n\npublic class Order {\n    public void pay(int x) {}\n\n    public void trim() {}\n}\n"),
        ("src/a/Svc.java", "package a;\n\nimport java.util.*;\n\nclass Svc {\n    void one(Order o) {\n        o.pay(1);\n    }\n\n    void two(Map<Long, Order> all, Optional<Order> opt, String s) {\n        all.get(1L).pay(2);\n        opt.get().pay(3);\n        opt.orElseThrow().pay(4);\n        s.toLowerCase().trim();\n        all.pay(5);\n    }\n}\n"),
    ]);
    assert_eq!(uses(&f, "Order.pay"), ["Svc.java:7 Sure"]);
    assert_eq!(unclear(&f, "Order.pay"), 3);
    assert_eq!(unclear(&f, "Order.trim"), 0);
    let out = text(&f, &["brief", "Order.pay"]);
    assert!(out.contains("not counted: 3 place(s)"), "{out}");
}

/// A removed function: users in the other language of the family and in pages are named beside the first user.
#[test]
fn a_removed_function_names_all_that_still_hold_it() {
    let f = committed(&[
        ("src/a/A.java", "package a;\n\npublic class A {\n    public int one(int x) {\n        return x;\n    }\n\n    public int two() {\n        return 2;\n    }\n}\n"),
        ("src/a/B.java", "package a;\n\nclass B {\n    int b(A a) {\n        return a.one(2);\n    }\n}\n"),
        ("src/a/C.kt", "package a\n\nfun c(a: A) = a.one(3)\n"),
        ("src/a/page.jsp", "<p><%= a.one(4) %></p>\n"),
    ]);
    f.write("src/a/A.java", "package a;\n\npublic class A {\n    public int two() {\n        return 2;\n    }\n}\n");
    f.update();
    let out = text(&f, &["brief", "--diff"]);
    let line = out.lines().find(|l| l.contains("removed: A.one")).unwrap();
    assert!(["src/a/B.java:5", "src/a/C.kt:3", "src/a/page.jsp:1"].iter().all(|p| line.contains(p)), "{out}");
}

#[test]
fn a_tested_type_is_taken_for_likely() {
    let f = project(&[
        ("src/shapes.kt", "package s\n\nopen class Shape\n\nclass Circle : Shape() {\n    fun radius() = 1\n}\n\nfun area(s: Shape) = when (s) {\n    is Circle -> s.radius()\n    else -> 0\n}\n"),
        ("src/pay.php", "<?php\nclass Event {}\n\nclass Order extends Event\n{\n    public function settle() {}\n}\n\nfunction run(Event $e)\n{\n    if ($e instanceof Order) {\n        $e->settle();\n    }\n}\n"),
        ("src/S.java", "class S {\n    void run(Thing t) {\n        t.settleAll();\n    }\n}\n\nclass Thing {}\n\nclass Other {\n    void settleAll() {}\n}\n"),
    ]);
    assert_eq!(uses(&f, "Circle.radius"), ["shapes.kt:10 Likely"]);
    assert_eq!(uses(&f, "Order::settle"), ["pay.php:12 Likely"]);
    // Java needs a cast there
    assert_eq!(uses(&f, "Other.settleAll"), NONE);
}

/// A variable with a new value, or the parameter of an inner function, does not keep the type from before.
#[test]
fn a_new_value_ends_the_type_of_a_variable() {
    let php = "<?php\nfunction owner(Order $x)\n{\n    $x->getId();\n    $x = $x->user;\n    return $x->getId();\n}\n\nfunction ids(array $orders, Order $x)\n{\n    $a = array_map(function ($x) { return $x->getId(); }, $orders);\n    $b = array_map(fn($x) => $x->getId(), $orders);\n    $x->getId();\n    foreach ($orders as $x) {\n        $x->getId();\n    }\n    [$x, $y] = $orders;\n    return $x->getId();\n}\n\nfunction made(array $all)\n{\n    /** @var Order $x */\n    foreach ($all as $x) {\n        $x->getId();\n    }\n}\n";
    let java = "class Main {\n    private Order item;\n\n    void run(java.util.List<User> users, java.util.List<Order> orders) {\n        for (Order e : orders) {\n            e.pay();\n        }\n        users.forEach(e -> e.pay());\n        users.forEach(item -> item.pay());\n        users.forEach((item) -> { item.pay(); });\n        item.pay();\n    }\n\n    <T> void other(T item) {\n        item.pay();\n    }\n}\n";
    let kotlin = "class Side(private val item: Order) {\n    fun run(users: List<User>) {\n        users.forEach { item -> item.close() }\n        item.close()\n    }\n}\n";
    let f = project(&[
        ("src/order.php", "<?php\nclass Order\n{\n    public function getId() {}\n}\n\nclass User\n{\n    public function getId() {}\n}\n"),
        ("src/use.php", php),
        ("src/Order.java", "class Order {\n    void pay() {}\n\n    void close() {}\n}\n"),
        ("src/User.java", "class User {\n    void pay() {}\n\n    void close() {}\n}\n"),
        ("src/Main.java", java),
        ("src/Side.kt", kotlin),
    ]);
    assert_eq!(uses(&f, "Order::getId"), ["use.php:13 Sure", "use.php:25 Sure", "use.php:4 Sure"]);
    assert_eq!(unclear(&f, "Order::getId"), 5);
    assert_eq!(uses(&f, "Order.pay"), ["Main.java:11 Sure", "Main.java:6 Sure"]);
    assert_eq!(unclear(&f, "User.pay"), 4);
    assert_eq!(uses(&f, "Order.close"), ["Side.kt:4 Likely"]);
}

/// `private Order $order` in the brackets of a constructor is a property.
#[test]
fn a_php_property_can_stand_in_the_constructor() {
    let f = project(&[
        ("src/order.php", "<?php\nclass Order\n{\n    public function pay() {}\n}\n\nclass Bill\n{\n    public function pay() {}\n}\n"),
        ("src/use.php", "<?php\nclass Desk\n{\n    public function __construct(\n        private readonly ?Order $order,\n    ) {}\n\n    function run()\n    {\n        $this->order->pay();\n    }\n}\n"),
    ]);
    assert_eq!(uses(&f, "Order::pay"), ["use.php:10 Sure"]);
}

#[test]
fn a_php_class_without_a_constructor_uses_the_one_above() {
    let f = committed(&[
        ("src/O.php", "<?php\nclass O\n{\n    public function __construct(int $x) {}\n}\n"),
        ("src/Q.php", "<?php\nclass Q extends O {}\n\nclass R extends Q {}\n\nclass Own extends O\n{\n    public function __construct() {}\n}\n"),
        ("src/f.php", "<?php\nfunction f()\n{\n    new Own();\n    new R(1);\n    return new Q(2);\n}\n"),
    ]);
    assert_eq!(uses(&f, "O::__construct"), ["f.php:5 Sure", "f.php:6 Sure"]);
    f.write("src/O.php", "<?php\nclass O\n{\n    public function __construct(string $x) {}\n}\n");
    f.update();
    let out = text(&f, &["brief", "--diff"]);
    assert!(out.contains("src/f.php"), "{out}");
}

/// The body of `new Panel() { … }` is a class of its own, below `Panel`.
#[test]
fn a_call_in_an_anonymous_class_asks_its_type_first() {
    let main = "class Main {\n    void close() {}\n\n    void own() {}\n\n    void open() {\n        new Panel() {\n            public void refresh() {\n                close();\n                this.close();\n                own();\n            }\n        };\n        close();\n        new Runnable() {\n            public void run() {\n                own();\n            }\n        };\n    }\n}\n";
    let f = project(&[
        ("src/Panel.java", "class Panel {\n    void close() {}\n\n    void refresh() {}\n}\n"),
        ("src/Main.java", main),
        ("src/pane.kt", "package k\n\nopen class Pane {\n    fun shut() {}\n}\n\nclass Host {\n    fun shut() {}\n\n    fun open() = object : Pane() {\n        fun go() {\n            shut()\n        }\n    }\n}\n"),
        ("src/pane.php", "<?php\nclass Base1\n{\n    function hide() {}\n}\n\nclass Host1\n{\n    function hide() {}\n\n    function open()\n    {\n        return new class(1) extends Base1 implements Some {\n            function go()\n            {\n                $this->hide();\n            }\n        };\n    }\n}\n"),
    ]);
    assert_eq!(uses(&f, "Main.close"), ["Main.java:14 Sure"]);
    assert_eq!(uses(&f, "Panel.close"), ["Main.java:10 Likely", "Main.java:9 Likely"]);
    assert_eq!(uses(&f, "Main.own"), ["Main.java:11 Sure", "Main.java:17 Sure"]);
    assert_eq!((uses(&f, "Pane.shut"), uses(&f, "Host.shut")), (vec!["pane.kt:12 Likely".to_owned()], vec![]));
    assert_eq!((uses(&f, "Base1::hide"), uses(&f, "Host1::hide")), (vec!["pane.php:16 Likely".to_owned()], vec![]));
}

#[test]
fn a_merge_that_is_not_finished_removes_no_function() {
    let f = committed(&[("src/A.java", "class A {\n    int one(int x) {\n        return 0;\n    }\n\n    int two() {\n        return 1;\n    }\n}\n")]);
    f.write("src/A.java", "class A {\n<<<<<<< HEAD\n    int one(int x) {\n        return 1;\n    }\n=======\n    int one(long x) {\n        return 2;\n    }\n>>>>>>> other\n\n    int two() {\n        return 1;\n    }\n}\n");
    f.update();
    let out = text(&f, &["brief", "--diff"]);
    assert!(out.contains("0 removed, 0 with a new signature, 1 changed inside") && out.contains("merge conflicts") && out.contains("src/A.java"), "{out}");
}

#[test]
fn java_calls_kotlin_by_the_names_that_the_compiler_gives() {
    let kotlin = "package a\n\nfun openShop() {}\n\nobject Reg {\n    fun put(x: Int) {}\n}\n\nclass Order {\n    companion object {\n        fun of() = Order()\n    }\n}\n\nclass Bill {\n    companion object Maker {\n        fun made() = Bill()\n    }\n}\n";
    let java = "package b;\n\nimport a.Bill;\nimport a.Order;\nimport a.OrdersKt;\nimport a.Reg;\nimport static a.OrdersKt.openShop;\n\nclass Main {\n    void run() {\n        OrdersKt.openShop();\n        openShop();\n        Reg.INSTANCE.put(1);\n        Order.Companion.of();\n    }\n}\n";
    let f = project(&[
        ("src/a/orders.kt", kotlin),
        ("src/a/named.kt", "@file:JvmName(\"Tools\")\n\npackage a\n\nfun clean() {}\n"),
        ("src/b/Main.java", java),
        ("src/b/T.java", "package b;\n\nimport a.Tools;\n\nclass T {\n    void run() {\n        Tools.clean();\n    }\n}\n"),
        ("src/b/main.kt", "package b\n\nimport a.Bill\nimport a.Order.Companion.of\n\nfun run() {\n    of()\n    Bill.made()\n}\n"),
    ]);
    assert_eq!(uses(&f, "openShop"), ["Main.java:11 Sure", "Main.java:12 Sure"]);
    assert_eq!(uses(&f, "Reg.put"), ["Main.java:13 Sure"]);
    assert_eq!(uses(&f, "Order.of"), ["Main.java:14 Sure", "main.kt:7 Likely"]);
    assert_eq!(uses(&f, "Bill.Maker.made"), ["main.kt:8 Likely"]);
    assert_eq!(uses(&f, "clean"), ["T.java:7 Likely"]);
}

#[test]
fn a_call_without_the_name_of_the_function_is_said() {
    let f = project(&[
        ("src/a.kt", "package a\n\nclass GetOrders {\n    operator fun invoke() = 1\n\n    fun plain() = 1\n}\n"),
        ("src/Order.java", "class Order {\n    String getTitle() {\n        return \"\";\n    }\n\n    void getaway() {}\n}\n"),
    ]);
    assert!(text(&f, &["brief", "GetOrders.invoke"]).contains("by a sign"));
    assert!(text(&f, &["brief", "Order.getTitle"]).contains("as a property"));
    assert!(!text(&f, &["brief", "GetOrders.plain"]).contains("note:") && !text(&f, &["brief", "Order.getaway"]).contains("note:"));
}

#[test]
fn a_crate_can_be_renamed_in_three_more_ways() {
    let core = [("crates/core/Cargo.toml", "[package]\nname = \"app-core\"\n"), ("crates/core/src/lib.rs", "pub fn load(x: &str) {}\n")];
    let user = "use base::load;\n\npub fn a() {\n    load(\"a\");\n}\n";
    for (root, member) in [
        ("[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.dependencies]\nbase = { package = \"app-core\", path = \"crates/core\" }\n", "[package]\nname = \"web\"\n\n[dependencies]\nbase.workspace = true\n"),
        ("[workspace]\n", "[package]\nname = \"web\"\n\n[dependencies.base]\npath = \"../core\"\npackage = \"app-core\"\n"),
        ("[workspace]\n", "[package]\nname = \"web\"\n\n[dependencies]\nbase = { path = \"../../packages/core\", package = \"app-core\" }\n"),
    ] {
        let f = project(&[&core[..], &[("Cargo.toml", root), ("crates/web/Cargo.toml", member), ("crates/web/src/lib.rs", user)]].concat());
        assert_eq!(uses(&f, "load"), ["lib.rs:4 Sure"], "{member}");
    }
}

#[test]
fn a_default_that_is_the_result_of_a_call_is_not_the_function() {
    let f = project(&[
        ("src/m.ts", "export function buildLogger(ns: string) {\n  return (m: string) => {};\n}\n\nexport default buildLogger(\"app\");\n"),
        ("src/u.ts", "import log from \"./m\";\n\nexport function go() {\n  log(\"x\");\n}\n"),
        ("src/n.ts", "export default class extends Base {\n}\n"),
    ]);
    assert_eq!(uses(&f, "buildLogger"), ["m.ts:5 Sure"]);
}

#[test]
fn a_type_parameter_stands_for_the_type_that_it_must_be_of() {
    let java = "class Gen<TItem extends Order> {\n    private TItem item;\n\n    void go() {\n        item.pay();\n        find().pay();\n    }\n\n    TItem find() {\n        return item;\n    }\n\n    <Free> void any(Free one) {\n        one.pay();\n    }\n}\n";
    let f = project(&[
        ("src/Order.java", "class Order {\n    void pay() {}\n\n    void close() {}\n}\n"),
        ("src/Bill.java", "class Bill {\n    void pay() {}\n\n    void close() {}\n}\n"),
        ("src/Gen.java", java),
        ("src/gen.kt", "class Box<Item : Order>(val item: Item) {\n    fun go() {\n        item.close()\n    }\n}\n\nfun <Some : Order> shut(one: Some) {\n    one.close()\n}\n"),
    ]);
    assert_eq!(uses(&f, "Order.pay"), ["Gen.java:5 Sure", "Gen.java:6 Sure"]);
    assert_eq!((uses(&f, "Bill.pay"), unclear(&f, "Bill.pay")), (vec![], 1));
    assert_eq!(uses(&f, "Order.close"), ["gen.kt:3 Likely", "gen.kt:8 Likely"]);
}

/// `export { default as Card } from "./card"`, and a file that imports `Card` from there.
#[test]
fn a_default_export_is_followed_through_an_index_file() {
    for name in ["CardImpl", "Card"] {
        let f = committed(&[
            ("src/card.ts", &format!("export default function {name}() {{}}\n")),
            ("src/index.ts", "export { default as Card } from \"./card\";\n"),
            ("src/page.ts", "import { Card } from \"./index\";\n\nexport function page() {\n  Card();\n}\n"),
        ]);
        assert!(uses(&f, name).contains(&"page.ts:4 Sure".to_owned()), "{name}");
        fs::remove_file(f.root.join("src/card.ts")).unwrap();
        f.update();
        let out = text(&f, &["brief", "--diff"]);
        assert!(out.contains("src/index.ts:1") && out.contains("src/page.ts:"), "{out}");
    }
}

/// The part of an f-string that says how a value is written can hold a call.
#[test]
fn a_call_in_the_format_of_an_f_string_is_a_use() {
    let f = project(&[("src/m.py", "def width():\n    return 3\n\n\ndef show(x):\n    return f\"{x:>{width()}} {x!r:{width()}.{width()}}\"\n")]);
    assert_eq!(uses(&f, "width").len(), 1);
    let r = Resolver::new(&f.store);
    let target = find::by_name(&r, "width").unwrap();
    assert_eq!(r.uses(&target[..1]).unwrap().lists[0][0].site.count, 3);
}

#[test]
fn a_file_that_became_a_folder_is_gone() {
    let f = committed(&[("src/a.js", "export function a() {}\n"), ("src/b.js", "export function b() {}\n")]);
    fs::remove_file(f.root.join("src/a.js")).unwrap();
    f.write("src/a.js/index.txt", "x\n");
    f.update();
    let out = text(&f, &["brief", "--diff"]);
    assert!(out.contains("removed: a src/a.js"), "{out}");
}

/// Twenty thousand calls in a row, as generated code has them: each one looked at all before it.
#[test]
fn a_long_chain_of_calls_is_quick() {
    let f = project(&[("src/A.java", &format!("class A {{\n    String a(StringBuilder b) {{\n        return b{}.toString();\n    }}\n}}\n", ".append(1)".repeat(20_000)))]);
    let start = std::time::Instant::now();
    f.write("src/A.java", &format!("class A {{\n    String b(StringBuilder b) {{\n        return b{}.toString();\n    }}\n}}\n", ".append(2)".repeat(20_000)));
    f.update();
    assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
}

/// `request.get()` asks the value that a file gives as its default; a list of functions is asked for the function.
#[test]
fn a_default_value_is_not_the_file_around_it() {
    let f = project(&[
        ("src/request.ts", "const request = extend({});\n\nexport default request;\n\nexport const get = (url: string) => {\n  return request.get(url);\n};\n"),
        ("src/api.ts", "function load() {}\n\nexport default { load };\n"),
        ("src/card.tsx", "const Card = () => {\n  return null;\n};\n\nexport default memo(Card);\n"),
        ("src/u.tsx", "import Tile from \"./card\";\nimport request from \"./request\";\nimport api from \"./api\";\n\nexport function go() {\n  request.get(\"x\");\n  api.load();\n  return <Tile />;\n}\n"),
    ]);
    assert_eq!((uses(&f, "get"), unclear(&f, "get")), (vec![], 1));
    assert!(uses(&f, "load").contains(&"u.tsx:7 Sure".to_owned()));
    assert!(uses(&f, "Card").contains(&"u.tsx:8 Sure".to_owned()), "{:?}", uses(&f, "Card"));
}
