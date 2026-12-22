//! `test_e3_model_speed.py`: the default of `min_coverage`.

use qkb::core::defaults;
use qkb::vectors;
use qlib::obj;

#[test]
fn min_coverage_default() {
    assert_eq!(defaults()["embedding"]["min_coverage"], 0.6);
    let empty = obj! {"embedding" => obj! {}};
    assert!((vectors::settings(empty.as_object().unwrap()).min_coverage - 0.6).abs() < f64::EPSILON);
}
