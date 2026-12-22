//! Port of plugins/q-design/skills/web/scripts/contrast_gate.py (RS-13).
//!
//! Checks configured semantic sRGB pairs and composites against their minimum contrast ratio.
//! Exit code: 0 = PASS, 1 = a pair is below its minimum, 2 = INCOMPLETE (a role is missing) or unusable input.

use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Value, f64_value, truthy};
use qlib::{fs, hash, num, obj, out, text, time};
use std::path::Path;

/// `KeyError` (a missing role: the check is reported as incomplete) and every other error (the run stops).
enum Stop {
    Key(String),
    Bad(String),
}

type Res<T> = Result<T, Stop>;

fn bad<T>(m: &str) -> Res<T> {
    Err(Stop::Bad(m.to_owned()))
}

fn color(v: &Value) -> Res<[f64; 3]> {
    let hex = v.as_str().and_then(|s| s.strip_prefix('#')).filter(|h| h.len() == 6);
    let hex = hex.filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
    let Some(n) = hex.and_then(|h| u32::from_str_radix(h, 16).ok()) else {
        return bad(&format!("Expected #RRGGBB color, got {}", pyjson::repr(v)));
    };
    Ok([n >> 16, n >> 8, n].map(|c| f64::from(c & 255) / 255.0))
}

/// Python 3.12 adds floats with a correction term (Neumaier).
fn py_sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let (mut sum, mut fix) = (0.0_f64, 0.0_f64);
    for x in values {
        let t = sum + x;
        fix += if sum.abs() >= x.abs() { (sum - t) + x } else { (x - t) + sum };
        sum = t;
    }
    sum + fix
}

fn luminance(rgb: [f64; 3]) -> f64 {
    let linear = |c: f64| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    py_sum([0.2126, 0.7152, 0.0722].into_iter().zip(rgb).map(|(w, c)| w * linear(c)))
}

/// WCAG 2.x contrast ratio of two sRGB colours (channels 0 to 1).
pub(crate) fn ratio(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn field<'a>(v: &'a Value, key: &str) -> Res<&'a Value> {
    v.get(key).ok_or_else(|| Stop::Key(key.to_owned()))
}

fn float(v: &Value) -> Res<f64> {
    let n = match v {
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        Value::String(s) => match text::py_float(s) {
            Some(x) => Some(x),
            None => return bad(&format!("could not convert string to float: {}", text::repr(s))),
        },
        _ => None,
    };
    n.ok_or_else(|| Stop::Bad("float() argument must be a string or a real number".to_owned()))
}

/// `data.get(key, [])` as a list.
fn list<'a>(data: &'a Value, key: &str) -> Res<&'a [Value]> {
    match data.get(key) {
        None => Ok(&[]),
        Some(Value::Array(a)) => Ok(a),
        Some(_) => bad(&format!("{key} must be a list")),
    }
}

fn filled<'a>(comp: &'a Value, key: &str) -> Res<&'a [Value]> {
    match comp.get(key) {
        Some(Value::Array(a)) if !a.is_empty() => Ok(a),
        _ => bad("Each composite needs nonempty backdrop and foreground lists"),
    }
}

/// The checks of one mode (light, dark, …).
struct Mode<'a> {
    name: &'a str,
    roles: &'a Map<String, Value>,
    missing: Vec<Value>,
    results: Vec<Value>,
    failed: usize,
}

impl Mode<'_> {
    fn resolve(&self, key: &Value) -> Res<[f64; 3]> {
        let Some(name) = key.as_str() else {
            return bad(&format!("a role must be a name or #RRGGBB, got {}", pyjson::repr(key)));
        };
        if name.starts_with('#') {
            return color(key);
        }
        self.roles.get(name).filter(|v| !v.is_null()).map_or_else(|| Err(Stop::Key(name.to_owned())), color)
    }

    fn absent(&mut self, role: &str, check: Value) {
        self.missing.push(obj! {"mode" => self.name, "check" => check, "role" => role});
    }

    /// A missing role is recorded for check `id`; any other error stops the run.
    fn known<T>(&mut self, r: Res<T>, id: &Value) -> Res<Option<T>> {
        match r {
            Ok(v) => Ok(Some(v)),
            Err(Stop::Key(role)) => {
                self.absent(&role, field(id, "id")?.clone());
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    fn result(&mut self, item: &Value, fg: &Value, bg: Value, value: f64, minimum: f64) -> Res<()> {
        let pass = value >= minimum;
        self.failed += usize::from(!pass);
        self.results.push(obj! {
            "mode" => self.name, "id" => field(item, "id")?.clone(), "foreground" => fg.clone(), "background" => bg,
            "ratio" => f64_value(num::round_n(value, 6)), "minimum" => f64_value(minimum), "pass" => pass,
        });
        Ok(())
    }

    fn check(&mut self, check: &Value) -> Res<()> {
        let minimum = float(field(check, "minimum")?)?;
        if !(1.0..=21.0).contains(&minimum) {
            return bad("minimum must be between 1 and 21");
        }
        let pair = || -> Res<_> {
            let (fg, bg) = (field(check, "foreground"), field(check, "background"));
            let fg = fg?;
            let first = self.resolve(fg)?;
            let bg = bg?;
            Ok((fg, bg, ratio(first, self.resolve(bg)?)))
        };
        let pair = pair();
        let Some((fg, bg, value)) = self.known(pair, check)? else { return Ok(()) };
        self.result(check, fg, bg.clone(), value, minimum)
    }

    fn composite(&mut self, comp: &Value) -> Res<()> {
        let (backdrops, foregrounds) = (filled(comp, "backdrops")?, filled(comp, "foregrounds")?);
        let (alpha, minimum) = (float(field(comp, "alpha")?)?, float(field(comp, "minimum")?)?);
        if !(0.0..=1.0).contains(&alpha) || !(1.0..=21.0).contains(&minimum) {
            return bad("Invalid alpha or minimum");
        }
        let surface = field(comp, "surface").and_then(|s| Ok((s, self.resolve(s)?)));
        let Some((surface, [r, g, b])) = self.known(surface, comp)? else { return Ok(()) };
        for backdrop in backdrops {
            let back = self.resolve(backdrop);
            let Some([r0, g0, b0]) = self.known(back, comp)? else { continue };
            let mixed = [(r, r0), (g, g0), (b, b0)].map(|(f, b)| alpha * f + (1.0 - alpha) * b);
            for fg in foregrounds {
                let front = self.resolve(fg);
                let Some(front) = self.known(front, comp)? else { continue };
                let background = obj! {
                    "surface" => surface.clone(), "alpha" => f64_value(alpha), "backdrop" => backdrop.clone(),
                    "compositedRgb" => mixed.map(f64_value).to_vec(),
                };
                self.result(comp, fg, background, ratio(front, mixed), minimum)?;
            }
        }
        Ok(())
    }
}

fn evaluate(data: &Value) -> Res<(Value, i32)> {
    if !data.is_object() {
        return bad("Input must be an object");
    }
    let modes = data.get("modes").and_then(Value::as_object).filter(|m| !m.is_empty());
    let Some(modes) = modes else { return bad("modes must be a nonempty object") };
    if !["checks", "composites"].iter().any(|k| data.get(k).is_some_and(truthy)) {
        return bad("At least one explicit check or composite is required");
    }
    let (mut results, mut missing, mut failed) = (Vec::new(), Vec::new(), 0);
    for (name, roles) in modes {
        let Some(roles) = roles.as_object() else { return bad("Each mode must map role names to colors") };
        let mut m = Mode { name, roles, missing: Vec::new(), results: Vec::new(), failed: 0 };
        for key in list(data, "requiredRoles")? {
            let role = key.as_str().map_or_else(|| pyjson::repr(key), str::to_owned);
            if roles.get(&role).is_none_or(Value::is_null) {
                m.absent(&role, "required-role".into());
            }
        }
        list(data, "checks")?.iter().try_for_each(|c| m.check(c))?;
        list(data, "composites")?.iter().try_for_each(|c| m.composite(c))?;
        results.append(&mut m.results);
        missing.append(&mut m.missing);
        failed += m.failed;
    }
    let (status, code) = match (failed, missing.is_empty()) {
        (0, true) => ("PASS", 0),
        (0, false) => ("INCOMPLETE", 2),
        _ => ("FAIL", 1),
    };
    let scope = data.get("scope").cloned();
    let result = obj! {
        "name" => data.get("name").cloned().unwrap_or_default(),
        "scope" => scope.unwrap_or_else(|| "Specified modeled pairs only; no deployed UI claim".into()),
        "status" => status, "publishEligibleUnderConfiguredGate" => code == 0, "computedChecks" => results.len(),
        "failedChecks" => failed, "missing" => missing, "results" => results,
    };
    Ok((result, code))
}

fn run(input: &str, output: Option<&str>) -> Result<i32, QErr> {
    let raw = std::fs::read(input).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => {
            QErr::failed(format!("[Errno 2] No such file or directory: {}", text::repr(input)))
        }
        _ => e.into(),
    })?;
    let (mut result, code) = evaluate(&pyjson::loads_bytes(&raw)?).map_err(|e| match e {
        Stop::Key(k) => QErr::failed(text::repr(&k)),
        Stop::Bad(m) => QErr::failed(m),
    })?;
    if let Some(m) = result.as_object_mut() {
        m.insert("inputSha256".into(), hash::sha256_hex(&raw).into());
        let now = time::Clock::system().now_utc();
        m.insert("calculatedAtUTC".into(), now.format("%Y-%m-%dT%H:%M:%S%.6f+00:00").to_string().into());
    }
    let payload = pyjson::dumps(&result, pyjson::Opts::utf8().indent(2));
    match output {
        Some(path) => fs::write_text_native(Path::new(path), &(payload + "\n"))?,
        None => out::line(&payload),
    }
    Ok(code)
}

const SPEC: Spec = Spec::new(
    "q design contrast-gate",
    &[Opt::value("output").help("write the result to this file instead of the screen")],
    &[Pos::one("input").help("JSON file with modes, checks and composites")],
);

/// `q design contrast-gate …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    run(a.pos("input").unwrap_or(""), a.value("output")).map_err(|e| QErr::usage(format!("ERROR: {}", e.msg)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_composites_and_missing_roles() -> Result<(), QErr> {
        let data = pyjson::loads(
            r##"{"modes":{"light":{"fg":"#000000","bg":"#ffffff"}},
            "checks":[{"id":"a","foreground":"fg","background":"bg","minimum":21},
                      {"id":"b","foreground":"none","background":"bg","minimum":3}],
            "composites":[{"id":"c","surface":"bg","alpha":0.5,"backdrops":["#000000"],"foregrounds":["bg"],"minimum":3}]
            }"##,
        )?;
        let Ok((v, code)) = evaluate(&data) else { return Err(QErr::failed("stopped")) };
        assert_eq!((code, v["computedChecks"].as_i64()), (2, Some(2)));
        assert_eq!(pyjson::dumps(&v["missing"], pyjson::Opts::utf8()), r#"[{"mode": "light", "check": "b", "role": "none"}]"#);
        assert_eq!(v["results"][0]["ratio"].as_f64(), Some(21.0));
        assert_eq!(v["results"][1]["background"]["compositedRgb"][0].as_f64(), Some(0.5));
        Ok(())
    }
}
