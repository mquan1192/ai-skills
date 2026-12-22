//! `test_e2_model_trust.py`: a search writes no model cache; a linked model folder is refused.

use crate::e_vectors::{garage, search_on};

#[test]
fn search_never_writes_cache() {
    let f = garage();
    search_on(&f, "how do I repair my automobile today");
    assert!(!f.root.join(".qkb/cache/model-hashes.json").exists());
}

#[cfg(unix)]
mod links {
    use crate::e_vectors::{MODEL, garage, search_on};
    use crate::support::{Fixture, error};
    use qkb::vectors;

    /// Move a file or folder away and put a link in its place.
    fn link(f: &Fixture, rel: &str) {
        let (from, to) = (f.root.join(rel), f.root.join("moved"));
        std::fs::rename(&from, &to).unwrap();
        std::os::unix::fs::symlink(&to, &from).unwrap();
    }

    #[test]
    fn linked_model_folder_refused() {
        let f = garage();
        link(&f, MODEL);
        let message = error(vectors::refresh(&f.store));
        assert!(message.to_lowercase().contains("link"), "{message}");
    }

    #[test]
    fn link_falls_back_to_text_search() {
        let f = garage();
        link(&f, &format!("{MODEL}/onnx"));
        let result = search_on(&f, "how do I repair my automobile today");
        assert_eq!(result["semantic"]["used"], false);
        assert_eq!(result["semantic"]["state"], "unavailable");
    }
}
