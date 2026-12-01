#!/usr/bin/env python3
# Packages smt_ribbon.oxt from the extension metadata and a built library.
# Usage: ./smt_ribbon/make-oxt.py [path-to-library]
import pathlib
import sys
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
LIBRARY = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "target/release/libsmt_ribbon.so"
OUTPUT = HERE / "smt_ribbon.oxt"

if not LIBRARY.is_file():
    sys.exit(f"make-oxt: library not found: {LIBRARY}\n"
             f"build it first with: cd {HERE} && cargo build --release")

with zipfile.ZipFile(OUTPUT, "w", zipfile.ZIP_DEFLATED) as archive:
    archive.write(HERE / "extension/description.xml", "description.xml")
    archive.write(HERE / "extension/smt_ribbon.component", "smt_ribbon.component")
    archive.write(HERE / "extension/META-INF/manifest.xml", "META-INF/manifest.xml")
    archive.write(LIBRARY, "libsmt_ribbon.so")

print(f"wrote {OUTPUT}")
