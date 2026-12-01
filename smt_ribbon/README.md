# smt_ribbon - Rust ribbon (NotebookBar) engine

LibreOffice's NotebookBar is built by C++ (VCL widgets, `SfxNotebookBar`, UNO dispatch). The
*decisions* - which UI file a mode maps to, whether a mode shows a ribbon, whether a ribbon
command is known - live here, in Rust. Everything else stays as it was.

```
Writer / Calc / Impress / Draw / Base
        |
        |  C++ (unchanged apart from the two call sites)
        v
include/smt_ribbon/smt_ribbon.hxx      <- C ABI + C++ helpers
        |
        +-- smt_ribbon/source/smt_ribbon.cxx   C++ shim + UNO job component
        |
        v  (static link, when configured with --enable-rust-ribbon)
smt_ribbon/src/lib.rs                  <- Rust engine (dependency free)
```

## What is Rust and what is not

| Part | Language |
|---|---|
| Mode resolution, `HasNotebookbar` lookup, command validation, `.ui` scanning | **Rust** |
| String marshalling, UNO/VCL plumbing, config writes | C++ (shim) |
| Ribbon rendering (VCL `NotebookBar`, widgets) | C++ (unchanged) |

Rust cannot draw the ribbon: there are no Rust bindings for VCL. The shim is the unavoidable
boundary, and it is deliberately small so the decisions stay in Rust.

## Building

```bash
./autogen.sh --enable-rust-ribbon ...   # adds -DSMT_RIBBON_HAVE_RUST and builds the crate
make -j4
```

`--enable-rust-ribbon` makes configure require `cargo`. Without the flag the module still builds:
the C++ fallback in `source/smt_ribbon.cxx` implements exactly the same rules, so the build never
depends on Rust.

## Tests and CLI

```bash
cd smt_ribbon
cargo test                       # 7 unit tests, including the C ABI round trip
cargo run --bin smt-ribbon -- resolve Base notebookbar_compact.ui
cargo run --bin smt-ribbon -- scan ../dbaccess/uiconfig/dbapp/ui/notebookbar.ui
cargo run --bin smt-ribbon -- validate ../dbaccess/uiconfig/dbapp/ui/notebookbar.ui known.txt
```

The CLI is dependency free and works before LibreOffice is built, so it can run in CI to check that
every ribbon button points at a real command (`known.txt` holds one `.uno:` command per line).

## UNO component

`source/smt_ribbon.cxx` also implements `org.smt.comp.RibbonModeJob` (`com.sun.star.task.Job`).
On startup it asks the engine which UI file `Applications/Base/Active` resolves to and updates
`ActiveBase`, so Base shows the ribbon mode the user selected even though it has no `SfxViewFrame`.

Package it as an extension:

```bash
./smt_ribbon/make-oxt.py            # writes smt_ribbon.oxt next to the script
```

## Layout

```
smt_ribbon/
  src/lib.rs                     engine + C ABI + tests
  src/bin/smt-ribbon.rs          CLI
  source/smt_ribbon.cxx          C++ shim + UNO job
  extension/                     description.xml, manifest.xml, smt_ribbon.component
  Cargo.toml
  CustomTarget_cargo.mk          cargo build --release
  Library_smt_ribbon.mk          gbuild library (+ static link of the crate)
  Module_smt_ribbon.mk
include/smt_ribbon/smt_ribbon.hxx
```
