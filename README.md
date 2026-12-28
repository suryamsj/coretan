# Coretan

App diagram desktop, 100% Rust (egui): gaya coretan Excalidraw, konektor dan shape ala draw.io.

    cargo run --release     # jalanin
    cargo test              # test + screenshot ke target/shots
    ./bundle.sh             # bikin dist/Coretan.app (macOS)

- 64 shape dalam 5 kategori: dasar, flowchart, data, software/UML, perangkat dan jaringan.
- Konektor nempel ke shape dan ikut bergerak; lurus, siku, atau lengkung. Garis siku dan lengkung
  muter sendiri kalau ada shape lain di jalannya.
- Bikin diagram dari keyboard: pilih shape, Tab buat nambah shape yang tersambung, Shift+Tab buat
  nambah di sebelahnya, ⌘+panah buat milih arahnya. Habis itu langsung ketik.
- Tabel ERD: kolom ditambah satu-satu di panel kanan, dan garis relasi bisa nempel ke kolomnya.
- Tampilan rapi atau coretan.
- Enam tema, masing-masing terang dan gelap, atau ikut sistem. Diatur di halaman Settings (⌘,), bareng
  bahasa, gaya awal gambar baru, dan grid.
- Menu native di macOS dan Windows. Di Linux menunya ada di dalam jendela.
- Kanvas selebar jendela, panelnya mengambang. Laci semua bentuk dibuka pakai ⌘B; panel gaya muncul
  sendiri kalau ada yang dipilih, dan bisa dimatiin pakai ⌘⇧B. Dua-duanya bisa dilebarin dengan narik
  tepinya. Di Windows dan Linux, ⌘ itu Ctrl.
- 9 template siap pakai: flowchart, ERD, use case, mind map, kerangka penelitian, struktur organisasi,
  alur proses, arsitektur sistem, dan timeline. Halaman sendiri juga bisa disimpan jadi template
  (File > Save page as a template).
- Auto layout ala Figma (⌘⇧A): beberapa shape dibungkus jadi satu kotak yang isinya selalu berjajar.
  Seret buat ganti urutan, masukin, atau ngeluarin; tahan ⌘ kalau nggak mau masuk. Kotak bisa ditaruh di
  dalam kotak. Kotak biasa yang udah ada isinya juga bisa dijadiin auto layout.
- Rapikan otomatis shape yang tersambung, ke bawah (⌘L) atau ke kanan (⌘⇧L).
- Simpan ke `.coretan`, export ke PDF (semua halaman, A4), PNG, dan SVG.
- Salin sebagai gambar (⌘⇧C), tinggal tempel di Word, PowerPoint, atau chat.
- Mode presentasi (⌘⇧P): tiap halaman jadi satu slide layar penuh. Tekan S buat munculin isinya satu
  per satu, L buat laser. Urutannya otomatis, atau atur sendiri di panel kanan.
- Cari teks di semua halaman (⌘F).
- Bahasa Inggris atau Indonesia, gantinya di menu View.

## Teks jadi diagram

Tempel teks Mermaid atau SQL langsung ke kanvas, atau buka File > Diagram from text (⌘⇧T) untuk lihat
pratinjaunya dulu. File `.mmd`, `.mermaid`, dan `.sql` juga bisa dibuka.

- Mermaid: `flowchart`, `sequenceDiagram`, `classDiagram`, `stateDiagram`, `erDiagram`, dan `mindmap`.
  Jenis lain, seperti `gantt`, belum bisa.
- SQL: `CREATE TABLE` beserta primary key dan foreign key-nya.

Sebaliknya, Edit > Copy as Mermaid (⌘⇧M) nyalin diagram jadi teks Mermaid. Tempel di README, dan
GitHub langsung nampilin gambarnya. Posisi, coretan bebas, dan teks lepas nggak ikut.

## Buka file draw.io dan Excalidraw

File > Open, atau seret filenya ke kanvas. Hasilnya jadi dokumen baru; file asli nggak diubah.
Yang belum kebawa: gambar dari URL internet (diganti kotak putus-putus), bentuk khusus library
seperti ikon AWS (jadi kotak biasa), gaya teks campuran dalam satu label, dan isian poligon bebas.

## Ikut bantu

Susunan kode, cara nambah shape, dan aturan kirim PR ada di [CONTRIBUTING.md](CONTRIBUTING.md).

## Lisensi

[MIT](LICENSE)
