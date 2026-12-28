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
| `src/images.rs` | Baca, simpan, dan tampilkan gambar |
| `src/import.rs` | Buka file `.drawio` dan `.excalidraw` |
| `src/ui.rs` | Tema, toolbar, inspector, dialog |
| `src/export.rs` | SVG dan PNG |

## Buka file draw.io dan Excalidraw

File > Open, atau seret filenya ke kanvas. Hasilnya jadi dokumen baru; file asli nggak diubah.
Yang belum kebawa: gambar dari URL internet (diganti kotak putus-putus), bentuk khusus library
seperti ikon AWS (jadi kotak biasa), gaya teks campuran dalam satu label, dan isian poligon bebas.

Nambah shape: tambahin di `ShapeKind` (model.rs), lalu `outline` di geom.rs.
