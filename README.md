# Coretan

App diagram desktop, 100% Rust (egui): gaya coretan Excalidraw, konektor dan shape ala draw.io.

    cargo run --release     # jalanin
    cargo test              # test + screenshot ke target/shots
    ./bundle.sh             # bikin dist/Coretan.app (macOS)

- 63 shape dalam 5 kategori: dasar, flowchart, data, software/UML, perangkat dan jaringan.
- Konektor nempel ke shape dan ikut bergerak; lurus, siku, atau lengkung.
- Tampilan rapi atau coretan, tema terang atau gelap.
- Menu native di macOS dan Windows. Di Linux menunya ada di dalam jendela.
- Sidebar kiri dan kanan bisa dilebarin (tarik tepinya) atau disembunyiin (⌘B dan ⌘⇧B;
  di Windows dan Linux Ctrl+B dan Ctrl+Shift+B).
- 9 template siap pakai: flowchart, ERD, use case, mind map, kerangka penelitian, struktur organisasi,
  alur proses, arsitektur sistem, dan timeline.
- Rapikan otomatis shape yang tersambung, ke bawah (⌘L) atau ke kanan (⌘⇧L).
- Simpan ke `.coretan`, export ke PDF (semua halaman, A4), PNG, dan SVG.
- Salin sebagai gambar (⌘⇧C), tinggal tempel di Word, PowerPoint, atau chat.
- Mode presentasi (⌘⇧P): tiap halaman jadi satu slide layar penuh.

## Teks jadi diagram

Tempel teks Mermaid atau SQL langsung ke kanvas, atau buka File > Diagram from text (⌘⇧T) untuk lihat
pratinjaunya dulu. File `.mmd`, `.mermaid`, dan `.sql` juga bisa dibuka.

- Mermaid: `flowchart`, `stateDiagram`, `erDiagram`, dan `mindmap`. Jenis lain, seperti
  `sequenceDiagram`, belum bisa.
- SQL: `CREATE TABLE` beserta primary key dan foreign key-nya.

## Buka file draw.io dan Excalidraw

File > Open, atau seret filenya ke kanvas. Hasilnya jadi dokumen baru; file asli nggak diubah.
Yang belum kebawa: gambar dari URL internet (diganti kotak putus-putus), bentuk khusus library
seperti ikon AWS (jadi kotak biasa), gaya teks campuran dalam satu label, dan isian poligon bebas.

## Ikut bantu

Susunan kode, cara nambah shape, dan aturan kirim PR ada di [CONTRIBUTING.md](CONTRIBUTING.md).

## Lisensi

[MIT](LICENSE)
