"""Tests of the liquid-glass skill: files, fallbacks, licence, wiring with web. Standard library only.

Run from the repository root:  python -I -B plugins/q-design/tests/test_liquid_glass.py
Red proof: LG_PLUGIN_DIR=<a changed copy of plugins/q-design> runs the same tests against that copy
(red_proof_liquid_glass.py makes the changed copies).
"""
import hashlib
import json
import os
import re
import subprocess
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.environ.get("LG_PLUGIN_DIR") or os.path.dirname(HERE)
SKILL = os.path.join(PLUGIN, "skills", "liquid-glass")
WEB = os.path.join(PLUGIN, "skills", "web")
CSS = os.path.join(SKILL, "assets", "css")
REACT = os.path.join(SKILL, "assets", "react")
BUNDLE = os.path.join(REACT, "liquid-glass")

# SHA-256 of the upstream files (archive of github.com/bilalgursen/liquid-glass received 2026-12-16)
UPSTREAM = {
    "LICENSE": "d2efc5797d974d50e4a7e6270bd6564be163ce3406d58398c5ddbc886e08d669",
    "dom-snapshot.ts": "75ed63f359151153fd4e94258f3fb415180452d32b0ddb22adc629475f48b04a",
    "engine.ts": "59740922602553684212aded79fae149e0284843b67629c0f46af0b89c3686d1",
    "glass-badge.tsx": "6ddc49e9e538bce5379dd4251117eb9ebaf9294e4c4df7a2149ba1e76350553f",
    "glass-card.tsx": "83cd1eb12d5e887bcd04331e3adc87a2d1ad0526c87276af31f4fa17269a3259",
    "glass-layer.tsx": "700aff9aeb168bcaa4a7e533ee5843f725902adab9f635f44620eb3ec23167c7",
    "glass-slide-to-confirm.tsx": "fb1083a108af0f5d60e4e6bf9601ffc7793fe75de129bb54b563d958259da4a6",
    "glass-action-button.tsx": "227dac31d4833a7e97b9b0bda82030b947c1197ac409ece6993a95fdbb6d8f1c",
    "glass-sweep.ts": "5d84860ff26ca212b1881b25d64f478de28dc1c99ea11a44c1f47efc327a2a7d",
    "glass-gather.ts": "88124e11e2e1921835b6776e067a4558ddca9c19fc463c455edbe27d42baf5c1",
    "glass-wave-model.ts": "fc3783318dd216818719805ee6663a3c7fb0ded32fbbc8614b108ce2ea6d1404",
    "glass-wave-renderer.ts": "a9521f8658633bab086b5ea9c594db53d473e763ff88a92a27440afcb7c06974",
}
# Copyright lines of the works named inside the bundled files (all MIT)
WORKS = ("Copyright (c) 2026 Jakub Antalik", "Copyright (c) 2026 Noman Ijaz", "Copyright (c) 2026 Kelvin Zhang",
         "Copyright (c) 2026 Glass HQ", "Copyright (c) 2024 Charles Yin")


def read(*parts):
    with open(os.path.join(*parts), encoding="utf-8") as handle:
        return handle.read()


def skill_texts():
    for current, dirs, names in os.walk(SKILL):
        dirs[:] = [d for d in dirs if d != "__pycache__"]
        for name in sorted(names):
            path = os.path.join(current, name)
            yield os.path.relpath(path, SKILL).replace(os.sep, "/"), read(path)


def script(name, *args):
    cmd = [sys.executable, "-I", "-B", os.path.join(WEB, "scripts", name)] + list(args)
    proc = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    return proc.returncode, proc.stdout.decode("utf-8", errors="replace")


class Wiring(unittest.TestCase):
    def test_description_asks_for_the_name(self):
        text = read(SKILL, "SKILL.md")
        desc = re.search(r'(?m)^description: "(.*)"$', text).group(1)
        parts = desc.split(" | ")
        self.assertEqual(len(parts), 3)
        self.assertIn("chỉ khi người dùng gọi đúng tên", parts[0])
        self.assertIn("only when the user asks for it by name", parts[1])
        self.assertNotIn("disable-model-invocation", text.split("---")[1])

    def test_body_and_reference_budgets(self):
        self.assertLessEqual(os.path.getsize(os.path.join(SKILL, "SKILL.md")), 6144)
        for name in os.listdir(os.path.join(SKILL, "references")):
            self.assertLessEqual(os.path.getsize(os.path.join(SKILL, "references", name)), 8192, name)

    def test_web_only_suggests(self):
        text = read(WEB, "SKILL.md")
        self.assertIn("/q-design:liquid-glass", text)
        for phrase in ("only when the user asks", "in ONE sentence", "never apply it yourself", "never repeat it after a no",
                       "never suggest it for dense tables or long forms"):
            self.assertIn(phrase, text)
        self.assertIn("/q-design:liquid-glass", read(WEB, "references", "glass.md"))

    def test_triggers_cover_both_directions(self):
        own = json.loads(read(PLUGIN, "evals", "liquid-glass.triggers.json"))["cases"]
        web = json.loads(read(PLUGIN, "evals", "web.triggers.json"))["cases"]
        for lang in ("vi", "en", "ja"):
            self.assertGreaterEqual(len([c for c in own if c["lang"] == lang and c["should_trigger"]]), 5)
            self.assertTrue([c for c in own if c["lang"] == lang and c.get("near") == "web"], lang)
            self.assertTrue([c for c in web if c["lang"] == lang and c.get("near") == "liquid-glass"], lang)

    def test_install_needs_a_yes(self):
        self.assertIn("without the user's yes", read(SKILL, "SKILL.md"))
        react = read(SKILL, "references", "react.md")
        self.assertIn("Run it only after a yes", react)
        for line in re.findall(r"(?m)^npx .*$", react):
            self.assertRegex(line, r"^npx [a-z-]+@\d+\.\d+\.\d+ ")


class PathA(unittest.TestCase):
    def setUp(self):
        self.css = read(CSS, "liquid-glass.css")
        self.js = read(CSS, "liquid-glass.js")

    def block(self, query):
        start = self.css.index(query)
        depth, i = 0, self.css.index("{", start)
        for j in range(i, len(self.css)):
            depth += {"{": 1, "}": -1}.get(self.css[j], 0)
            if depth == 0:
                return self.css[i:j]
        self.fail("unclosed block: " + query)

    def test_solid_is_the_base_and_blur_is_an_upgrade(self):
        before = self.css[:self.css.index("@supports")]
        self.assertRegex(before, r"(?s)\.lg \{[^}]*background: var\(--lg-solid\)")
        self.assertNotIn("backdrop-filter:", re.sub(r"/\*.*?\*/", "", before, flags=re.S))
        for value in re.findall(r"--lg-solid: ([^;]+);", self.css):
            self.assertRegex(value, r"^#[0-9a-f]{6}$")          # opaque

    def test_fallbacks_end_in_the_solid_look(self):
        for query in ("@media (prefers-reduced-transparency: reduce)", "@media (prefers-contrast: more)",
                      "@media (forced-colors: active)"):
            body = self.block(query)
            self.assertIn(".lg__lens { display: none; }", body, query)
            self.assertRegex(body, r"background: (var\(--lg-solid\)|Canvas)", query)
        self.assertIn(":root[data-lg-solid] .lg > .lg__lens { display: none; }", self.css)
        self.assertIn("transition: none", self.block("@media (prefers-reduced-motion: reduce)"))

    def test_contrast_file_matches_the_css_and_passes(self):
        data = json.loads(read(CSS, "contrast.json"))
        alphas = {float(a) for a in re.findall(r"--lg-tint: rgb\([^/]*/ ([\d.]+)\)", self.css)}
        self.assertEqual(alphas, {c["alpha"] for c in data["composites"]})
        for mode in data["modes"].values():
            for role, var in (("text", "--lg-text"), ("solid", "--lg-solid"), ("focus", "--lg-focus")):
                self.assertIn("%s: %s;" % (var, mode[role]), self.css)
            rgb = " ".join(str(int(mode["tint"][i:i + 2], 16)) for i in (1, 3, 5))
            self.assertIn("--lg-tint: rgb(%s /" % rgb, self.css)
        for path in (os.path.join(CSS, "contrast.json"), os.path.join(REACT, "extras", "contrast.json")):
            code, out = script("contrast_gate.py", path)
            self.assertEqual(code, 0, out)

    def test_script_filter_region_is_in_px(self):
        # width "100%" of an inline svg of size 0 is 0: the filter then bends nothing (bug found 2026-12-16)
        code = re.sub(r"/\*.*?\*/", "", self.js, flags=re.S)
        self.assertNotIn("%\"", code)
        self.assertRegex(code, r'filter\.setAttribute\("width", w\)')

    def test_script_stops_for_every_fallback(self):
        for query in ("prefers-reduced-transparency: reduce", "prefers-contrast: more", "forced-colors: active"):
            self.assertIn(query, self.js)
        self.assertIn("data-lg-solid", self.js)

    def test_sample_is_offline_and_lint_clean(self):
        for rel, text in skill_texts():
            if rel.startswith("assets/css/"):
                self.assertNotRegex(text.replace("http://www.w3.org/2000/svg", ""), r"https?://|@import|fetch\(", rel)
        code, out = script("ui_lint.py", CSS)
        self.assertEqual(code, 0, out)

    def test_sample_renders(self):
        code, out = script("render_check.py", os.path.join(CSS, "demo.html"))
        if code == 3:
            self.skipTest("no browser that renders here")
        self.assertEqual(code, 0, out)


class PathB(unittest.TestCase):
    def test_bundle_is_the_upstream_text(self):
        self.assertEqual(sorted(os.listdir(BUNDLE)), sorted(list(UPSTREAM) + ["THIRD-PARTY-LICENSES.txt"]))
        for name, want in UPSTREAM.items():
            with open(os.path.join(BUNDLE, name), "rb") as handle:
                self.assertEqual(hashlib.sha256(handle.read()).hexdigest(), want, name)

    def test_bundle_imports_only_react_and_itself(self):
        for name in os.listdir(BUNDLE):
            for target in re.findall(r"(?m)^(?:import|export)\b.*?\bfrom '([^']+)'", read(BUNDLE, name)):
                if target.startswith("./"):
                    self.assertTrue(any(os.path.isfile(os.path.join(BUNDLE, target[2:] + e)) for e in (".ts", ".tsx")),
                                    "%s -> %s" % (name, target))
                else:
                    self.assertIn(target, ("react", "react-dom"), name)

    def test_extras_cover_transparency_and_forced_colours(self):
        hook = read(REACT, "extras", "use-solid-glass.ts")
        for part in ("prefers-reduced-transparency: reduce", "prefers-contrast: more", "data-lg-solid", "() => true"):
            self.assertIn(part, hook)
        self.assertIn("@media (forced-colors: active)", read(REACT, "extras", "glass-fallback.css"))
        sample = read(REACT, "extras", "example.tsx")
        self.assertIn("tint={solid ? 1 : 0.75}", sample)
        self.assertIn("shimmer={false}", sample)


    def test_path_b_states_what_was_tested(self):
        skill, react = read(SKILL, "SKILL.md"), read(SKILL, "references", "react.md")
        for text in (skill, react):
            self.assertNotIn("xperimental", text)
            self.assertIn("headless Chromium", text)                              # the limit of the trial
            self.assertIn("erasableSyntaxOnly", text)                             # the step one component needs
        self.assertIn("(real devices, Safari, Firefox, performance)", skill)
        tested = react[react.index("## 6. Tested"):]
        for version in ("react-dom 19.3.1", "TypeScript 7.1.2", "Vite 8.4.5", "@tailwindcss/vite 4.3.5"):
            self.assertIn(version, tested)
        self.assertIn("Not tested: Safari, Firefox, real devices", tested)
        self.assertIn("Path A is the default", react)

    def test_docs_agree_on_what_was_tested(self):
        # user-facing pages: the old mark is gone, the limit stays
        for parts in (("README.md",), ("README.en.md",), ("docs", "limitations.md")):
            text = read(PLUGIN, *parts)
            self.assertNotRegex(text, r"not compiled or run|chưa biên dịch / chạy thử", parts[-1])
            line = [row for row in text.splitlines() if "React" in row and "Safari" in row]
            self.assertTrue(line, "%s: no line that names the browsers not tried" % parts[-1])


class Licence(unittest.TestCase):
    def test_bundle_carries_the_licence_of_every_work(self):
        text = read(BUNDLE, "THIRD-PARTY-LICENSES.txt")
        for line in WORKS[1:]:
            self.assertIn(line, text)
        self.assertEqual(text.count("Permission is hereby granted, free of charge"), 4)
        self.assertEqual(text.count("THE SOFTWARE IS PROVIDED \"AS IS\""), 4)
        for name in ("glass-wave-model.ts", "glass-wave-renderer.ts"):        # Distortion Waves: in the files themselves
            head = read(BUNDLE, name)[:3000]
            self.assertIn("Copyright (c) 2026 Jakub Antalik", head)
            self.assertIn("Permission is hereby granted", head)

    def test_notices_carry_authors_and_licence_text(self):
        text = read(PLUGIN, "THIRD-PARTY-NOTICES.md")
        flat = re.sub(r"\s+", " ", text)
        for line in ("Copyright (c) 2026 Bilal Abdullah Gürşen", "Copyright (c) 2026 Peilin Wu") + WORKS:
            self.assertIn(line, text)
        self.assertGreaterEqual(flat.count("The above copyright notice and this permission notice shall be included in all copies"), 2)
        for name in ("Distortion Waves", "Glisse", "glimm", "Glass HQ", "Liquid Glass Studio", "not affiliated with"):
            self.assertIn(name, text)

    def test_every_work_named_in_the_code_is_in_both_notices(self):
        code = "\n".join(read(BUNDLE, n) for n in UPSTREAM if n != "LICENSE")
        for text in (read(PLUGIN, "THIRD-PARTY-NOTICES.md"), read(BUNDLE, "THIRD-PARTY-LICENSES.txt")):
            for name in ("motion-primitives", "glimm", "Glisse", "Liquid Glass Studio"):
                self.assertIn(name, code)
                self.assertIn(name, text)
            line = next(x for x in text.splitlines() if "glass-gather.ts" in x and "ported" in x)
            self.assertIn("glass-action-button.tsx", line)

    def test_no_apple_material(self):
        for rel, _text in skill_texts():
            self.assertNotRegex(rel, r"(^|/)hig(/|-)|\.(woff2?|ttf|otf|png|jpe?g|icns)$")
        for rel, text in skill_texts():
            if not rel.startswith("assets/react/liquid-glass/"):
                self.assertNotRegex(text, r"SF Pro|SF Symbols|-apple-system|developer\.apple\.com", rel)
        self.assertIn("not affiliated with or endorsed by Apple", read(SKILL, "SKILL.md"))


if __name__ == "__main__":
    unittest.main()
