#!/usr/bin/env python3
"""Compile Haven's two Scene implementations without either UI application's dependencies."""
import argparse
import hashlib
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASE = "e158d78219dc03326407d257501372bb97a63e9f"


def original(name):
    return subprocess.check_output(
        ["git", "-C", ROOT, "show", f"{BASE}:vendor/gpui/src/{name}.rs"], text=True
    )


def scene(source):
    # No scheduler, replay or batching edits. Omit derives and unrelated construction methods.
    source = source.replace("use schemars::JsonSchema;", "")
    source = source.replace("use serde::{Deserialize, Serialize};", "")
    source = source.replace(", Serialize, Deserialize, JsonSchema", "")
    source = source.replace("core_video::pixel_buffer::CVPixelBuffer", "usize")
    source = source[:source.index("impl PathVertex<Pixels>")]
    for name in ("TransformationMatrix", "Default for TransformationMatrix", "Path<Pixels>"):
        start = source.index(f"impl {name} {{")
        end = source.index("\n}", start) + 2
        source = source[:start] + source[end:]
    return source


def geometry():
    source = original("geometry")
    # Extract the exact methods used for clipping and bounds-tree costs.
    def method(name):
        start = source.index(f"    pub fn {name}(")
        end = source.index("\n    }", start) + 6
        return source[start:end] + "\n"
    point = "".join(method(n) for n in ("min", "max"))
    bounds = "".join(method(n) for n in (
        "from_corners", "right", "bottom", "bottom_right", "half_perimeter",
        "intersects", "intersect", "union", "is_empty",
    ))
    return ("impl<T: Clone + PartialOrd> Point<T> {\n" + point + "}\n"
            "impl<T: Clone + PartialOrd + Default + Add<Output=T> + Sub<Output=T>> "
            "Bounds<T> {\n" + bounds + "}\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--hemlock", type=Path, default=ROOT.parent / "hemlock",
                        help="local Hemlock source, defaults to a sibling hemlock checkout")
    parser.add_argument("--samples", type=int, default=15)
    parser.add_argument("--iterations", type=int, default=100)
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("this benchmark uses the macOS thread CPU clock")
    if args.samples <= 0 or args.iterations <= 0:
        parser.error("samples and iterations must be positive")
    hemlock = args.hemlock.resolve()
    if not (hemlock / "Cargo.toml").is_file():
        parser.error("pass --hemlock pointing to your local Hemlock source")
    current, = (p for p in (ROOT / "vendor").glob("*/src/scene.rs")
                if "hemlock::DisplayList" in p.read_text())
    digest = hashlib.sha256()
    for file in [current, hemlock / "bindings/lib.rs", *sorted((hemlock / "core").glob("*.blood"))]:
        if file.is_file():
            digest.update(file.read_bytes())
    print(f"GPUI {BASE}   adapter {current.relative_to(ROOT)}", flush=True)
    print(f"Hemlock {hemlock}   {args.samples} paired samples of {args.iterations} frames", flush=True)
    print(f"adapter and library source sha256 {digest.hexdigest()}", flush=True)
    subprocess.run(["rustc", "--version"], check=True)
    with tempfile.TemporaryDirectory(prefix="haven-scheduler-") as tmp:
        out = Path(tmp)
        (out / "bounds_tree.rs").write_text(original("bounds_tree"))
        (out / "geometry.rs").write_text(geometry())
        (out / "baseline.rs").write_text(scene(original("scene")))
        (out / "candidate.rs").write_text(scene(current.read_text()))
        (out / "main.rs").write_text((HERE / "main.rs").read_text())
        subprocess.run(["cargo", "build", "--offline", "--locked", "--release",
                        "--manifest-path", hemlock / "Cargo.toml", "--target-dir", out / "target"],
                       check=True)
        lib = out / "target/release/libhemlock.rlib"
        subprocess.run(["rustc", "--edition=2024", "-O", "--extern", f"hemlock={lib}",
                        out / "main.rs", "-o", out / "bench"], check=True)
        subprocess.run([out / "bench", str(args.samples), str(args.iterations)], check=True)


if __name__ == "__main__":
    main()
