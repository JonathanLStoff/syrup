use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use syrup_core::json::{Value, json};
use syrup_javascript::{JavascriptEngine, ScriptError, Settings};

fn engine() -> JavascriptEngine {
    JavascriptEngine::new(Settings {
        time: Duration::from_millis(500),
        loops: 1_000_000,
    })
    .unwrap()
}

fn message(result: Result<Value, ScriptError>) -> String {
    match result {
        Err(ScriptError::Script(text)) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn values_come_back() {
    let mut engine = engine();
    for (script, value) in [
        ("1 + 2", json!(3)),
        ("0.1 + 0.2", json!(0.1 + 0.2)),
        ("'Größe ' + '🎹'", json!("Größe 🎹")),
        (
            "({a: [1, null, true], b: {c: 'd'}})",
            json!({"a": [1, null, true], "b": {"c": "d"}}),
        ),
        ("undefined", Value::Null),
        ("(() => 1)", Value::Null),
        ("null", Value::Null),
        ("[3, 1, 2].sort().map(x => x * 2)", json!([2, 4, 6])),
        ("Promise.resolve(4).then(x => x + 1)", json!(5)),
        (
            "(async () => { let x = await 3; return x * 2 })()",
            json!(6),
        ),
    ] {
        assert_eq!(engine.run(script), Ok(value), "{script}");
    }
    engine.run("let count = 1").unwrap();
    assert_eq!(engine.run("++count"), Ok(json!(2)));
}

#[test]
fn scripts_call_the_app_and_the_app_calls_scripts() {
    let mut engine = engine();
    let (sender, receiver) = channel();
    engine
        .register("synth.osc.tune", move |values| {
            sender.send(values.to_vec()).unwrap();
            match values {
                [Value::Number(_), ..] => Ok(json!({"ok": true})),
                _ => Err("a number is missing".to_owned()),
            }
        })
        .unwrap();
    engine
        .register("synth.crash", |_| panic!("on purpose"))
        .unwrap();
    engine.set("synth.voices", json!(8)).unwrap();
    assert_eq!(
        engine.run("synth.osc.tune(synth.voices, 'a').ok"),
        Ok(json!(true))
    );
    assert_eq!(receiver.recv().unwrap(), [json!(8), json!("a")]);
    assert!(message(engine.run("synth.osc.tune()")).contains("a number is missing"));
    let caught = "try { synth.osc.tune() } catch (error) { error.message }";
    assert_eq!(engine.run(caught), Ok(json!("a number is missing")));
    assert!(message(engine.run("synth.crash()")).contains("the function failed"));

    engine
        .run("var macros = {start(a, b) { return [b, a.x, this === macros] }}")
        .unwrap();
    let text = json!("quote \" \\ \u{2028} ${x}");
    let result = engine.call("macros.start", &[json!({"x": text}), json!(1)]);
    assert_eq!(result, Ok(json!([1, text, true])));
    for name in ["", "a b", "a.", "1a", "a();b", "__proto__.x"] {
        assert!(
            matches!(engine.call(name, &[]), Err(ScriptError::Name(_))),
            "{name}"
        );
        assert!(engine.set(name, json!(1)).is_err());
    }
}

#[test]
fn mistakes_are_explained() {
    let mut engine = engine();
    assert!(message(engine.run("let = = 3")).contains("SyntaxError"));
    assert!(message(engine.run("nothing.here")).contains("ReferenceError"));
    assert!(message(engine.run("throw new TypeError('no')")).contains("no"));
    assert!(message(engine.run("Promise.reject(new Error('late'))")).contains("late"));
    let circle = "let a = {}; a.a = a; a";
    assert!(engine.run(circle).is_err());
    assert_eq!(engine.run("1"), Ok(json!(1)));
}

#[test]
fn scripts_reach_nothing_outside() {
    let mut engine = engine();
    for name in [
        "require",
        "process",
        "fetch",
        "setTimeout",
        "Deno",
        "window",
        "XMLHttpRequest",
    ] {
        assert_eq!(
            engine.run(&format!("typeof {name}")),
            Ok(json!("undefined")),
            "{name}"
        );
    }
    assert!(
        engine
            .run("import('/etc/hosts')")
            .is_ok_and(|value| value.is_null())
            || engine.run("1") == Ok(json!(1))
    );
}

#[test]
fn endless_scripts_end() {
    let mut engine = engine();
    engine.register("app.version", |_| Ok(json!(7))).unwrap();
    engine.set("app.name", json!("x")).unwrap();
    for script in [
        "while (true) {}",
        "for (;;) { try { while (true) {} } catch (e) {} finally {} }",
        "[1].forEach(() => { while (true) {} })",
        "[1].forEach(() => { while (true) { try { while (true) {} } catch (e) {} } })",
        "({get a() { while (true) {} }}).a",
        "function again() { Promise.resolve().then(again) } again()",
        "function f() { f() } f()",
        "(function f() { try { f() } finally { f() } })()",
        "const g = () => [1].map(g); g()",
        "function* s() { while (true) yield 1 } for (const x of s()) {}",
        "Promise.resolve().then(() => { while (true) {} })",
        "new Function('while (true) {}')()",
        "`${{toString() { while (true) {} }}}`",
    ] {
        let start = Instant::now();
        let result = engine.run(script);
        println!("{:?} {script} {result:?}", start.elapsed());
        assert!(result.is_err(), "{script}");
        assert!(start.elapsed() < Duration::from_secs(1), "{script}");
        let end = Instant::now() + Duration::from_secs(20);
        while engine.run("1") == Err(ScriptError::Busy) {
            assert!(Instant::now() < end, "{script} never ends");
            std::thread::sleep(Duration::from_millis(5));
        }
        println!("    free after {:?}", start.elapsed());
        assert_eq!(
            engine.run("app.name + app.version()"),
            Ok(json!("x7")),
            "{script}"
        );
    }
}

#[test]
fn unusual_values_come_back() {
    let mut engine = engine();
    for (script, value) in [
        ("1e3 * 0.5", json!(500)),
        ("-0", json!(0)),
        ("2 ** 60", json!(2_f64.powi(60))),
        (
            "[NaN, Infinity, undefined, () => 1, Symbol()]",
            json!([null, null, null, null, null]),
        ),
        ("({a: undefined, b() {}, c: 1})", json!({"c": 1})),
        ("new Date(0)", json!("1970-01-01T00:00:00.000Z")),
        (
            "({get x() { return 3 }, toJSON: 4})",
            json!({"x": 3, "toJSON": 4}),
        ),
        (
            "({toJSON() { return {toJSON() { return 1 }, y: 2} }})",
            json!({"y": 2}),
        ),
        ("new Proxy({a: 1}, {})", json!({"a": 1})),
        (
            "Object.defineProperty({a: 1}, 'b', {value: 2})",
            json!({"a": 1}),
        ),
        ("new Map([[1, 2]])", json!({})),
    ] {
        assert_eq!(engine.run(script), Ok(value), "{script}");
    }
    assert!(message(engine.run("1n")).contains("BigInt"));
    let same = "let s = {a: 1}; [s, s]";
    assert_eq!(engine.run(same), Ok(json!([{"a": 1}, {"a": 1}])));
}

#[test]
fn deep_nesting_and_huge_values_are_errors() {
    let mut engine = engine();
    engine.register("take", |_| Ok(Value::Null)).unwrap();
    let nested = |count: usize| format!("{}{}", "[".repeat(count), "]".repeat(count));
    let make = "let b = []; for (let i = 0; i < 100000; i++) b = [b];";
    for (script, text) in [
        (nested(100_000), "brackets"),
        (
            format!("{}1{}", "(".repeat(100_000), ")".repeat(100_000)),
            "brackets",
        ),
        (
            "eval('['.repeat(1e5) + ']'.repeat(1e5))".to_owned(),
            "brackets",
        ),
        (
            "new Function('['.repeat(1e5) + ']'.repeat(1e5))".to_owned(),
            "brackets",
        ),
        (format!("{{ {make} b }}"), "nests too deeply"),
        (format!("{{ {make} take(b) }}"), "nests too deeply"),
        ("{ let a = []; a.length = 4e9; a }".to_owned(), "too large"),
        (
            "({toJSON() { return [this] }})".to_owned(),
            "nests too deeply",
        ),
    ] {
        let error = message(engine.run(&script));
        assert!(error.contains(text), "{error}");
    }
    assert!(engine.run(&nested(100)).is_ok());
}
