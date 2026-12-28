# Coretan

App diagram desktop, 100% Rust (egui): gaya coretan Excalidraw, konektor dan shape ala draw.io.

    cargo run --release     # jalanin
    cargo test              # test + screenshot ke target/shots
    ./bundle.sh             # bikin dist/Coretan.app (macOS)

| File | Isi |
| --- | --- |
| `src/model.rs` | Format dokumen `.coretan` (JSON) |
| `src/geom.rs` | Outline shape, hit-test, routing konektor |
| `src/scene.rs` | Elemen jadi primitif gambar, efek sketchy, cache |
| `src/app.rs` | State, interaksi kanvas, undo, file |
| `src/ui.rs` | Tema, toolbar, inspector, dialog |
| `src/export.rs` | SVG dan PNG |

Nambah shape: tambahin di `ShapeKind` (model.rs), lalu `outline` di geom.rs.
