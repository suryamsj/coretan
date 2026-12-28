# Coretan

App diagram desktop, 100% Rust (egui): gaya coretan Excalidraw, konektor dan shape ala draw.io.

    cargo run --release     # jalanin
    cargo test              # test + screenshot ke target/shots
    ./bundle.sh             # bikin dist/Coretan.app (macOS)

- 85 shape dalam 6 kategori: dasar, flowchart, proses bisnis (BPMN), data, software/UML, perangkat dan jaringan.
- 227 logo teknologi (bahasa, framework, database, cloud, AI, dan lainnya) di laci bentuk, tab Tech. Shape
  yang udah ada juga bisa dikasih logo di panel kanan, atau sekaligus semua lewat Arrange > Add logos by name.
- Simulasi beban (⌘R): lihat request ngalir di diagram arsitektur, dan siapa yang duluan nyerah.
- Konektor nempel ke shape dan ikut bergerak; lurus, siku, atau lengkung. Garis siku dan lengkung
  muter sendiri kalau ada shape lain di jalannya.
- Bikin diagram dari keyboard: pilih shape, Tab buat nambah shape yang tersambung, Shift+Tab buat
  nambah di sebelahnya, ⌘+panah buat milih arahnya. Habis itu langsung ketik.
- Tabel ERD: kolom ditambah satu-satu di panel kanan, dan garis relasi bisa nempel ke kolomnya.
- Relasi siap pakai: tinggal pilih one to one, one to many, many to many (notasi crow's foot), atau relasi
  UML kayak inheritance dan composition. Kedua ujung garis juga bisa dikasih tulisan sendiri.
- Swimlane beneran: lajurnya bisa ditambah, dipindah, dan diputar, dan isinya ikut.
- Gantt chart: batang pekerjaan ditarik langsung di kanvas, lengkap dengan ketergantungan dan hari kerja.
- Pengaturan khusus tiap diagram (kolom, lajur, pekerjaan, konektor, simulasi) punya tab sendiri di panel kanan,
  terpisah dari gaya umumnya.
- Kunci objek (⌘⇧K) biar latar nggak ikut kegeser. Diklik tetap kepilih, jadi gampang dibuka lagi.
- Tautan: shape bisa ngarah ke halaman lain atau alamat web. Bisa diklik juga pas presentasi, dan ikut ke SVG.
- Tampilan rapi atau coretan.
- Enam tema, masing-masing terang dan gelap, atau ikut sistem. Diatur di halaman Settings (⌘,), bareng
  bahasa, gaya awal gambar baru, dan grid.
- Menu native di macOS dan Windows. Di Linux menunya ada di dalam jendela.
- Kanvas selebar jendela, panelnya mengambang. Laci semua bentuk dibuka pakai ⌘B; panel gaya muncul
  sendiri kalau ada yang dipilih, dan bisa dimatiin pakai ⌘⇧B. Dua-duanya bisa dilebarin dengan narik
  tepinya. Di Windows dan Linux, ⌘ itu Ctrl.
- 16 template siap pakai: flowchart, ERD, use case, mind map, kerangka penelitian, struktur organisasi,
  alur proses, arsitektur sistem, timeline, Gantt chart, dan enam sistem yang siap disimulasikan. Halaman sendiri juga bisa disimpan jadi template
  (File > Save page as a template).
- Auto layout ala Figma (⌘⇧A): beberapa shape dibungkus jadi satu kotak yang isinya selalu berjajar.
  Seret buat ganti urutan, masukin, atau ngeluarin; tahan ⌘ kalau nggak mau masuk. Kotak bisa ditaruh di
  dalam kotak. Kotak biasa yang udah ada isinya juga bisa dijadiin auto layout.
- Rapikan otomatis shape yang tersambung, ke bawah (⌘L) atau ke kanan (⌘⇧L).
- Simpan ke `.coretan`, export ke PDF (semua halaman, A4), PNG, SVG, draw.io, dan Excalidraw.
- Salin sebagai gambar (⌘⇧C), tinggal tempel di Word, PowerPoint, atau chat.
- Mode presentasi (⌘⇧P): tiap halaman jadi satu slide layar penuh. Tekan S buat munculin isinya satu
  per satu, L buat laser. Urutannya otomatis, atau atur sendiri di panel kanan.
- Cari teks di semua halaman (⌘F).
- Bahasa Inggris atau Indonesia, gantinya di menu View.

## Simulasi beban

Sambungin client ke layanan, database, dan lainnya pakai panah, terus tekan ⌘R. Paling cepat nyobanya dari
template di kelompok "Ready to simulate": web sederhana, toko online, aplikasi mobile, chatbot AI, blog di
balik CDN, dan pelacakan perjalanan. Titik lemahnya beda-beda.

- Cuma buat diagram sistem. Flowchart, mind map, dan sejenisnya isinya langkah atau gagasan, jadi tombolnya
  mati di situ.
- Geser bebannya dari 1 sampai 10.000 request per detik. Tiap komponen nampilin seberapa sibuk, 1% yang
  paling lambat, dan yang antre. Titik merah di garis itu request yang gagal.
- Tombol "Find the limit" nyari beban tertinggi yang masih kuat, dan komponen yang pertama nyerah.
- Klik satu komponen, terus di tab **Simulation** atur peran, jumlah salinan, slot, waktu kerja, atau isi cache-nya. Hasilnya
  langsung kelihatan, simulasinya nggak perlu diulang.
- Load balancer, rate limiter, dan antrean juga punya salinan dan batas per detik, jadi bisa ikut kewalahan.
- Matiin beberapa salinan lewat **Down** buat lihat efeknya: load balancer ngelewatin yang mati, dan cache yang mati
  bikin semuanya jatuh ke database.
- Client bisa menyerah kalau kelamaan nunggu, dan nyoba lagi. Pas sistemnya udah penuh, itu malah nambah beban.
- Komponen yang salinannya lebih dari satu digambar bertumpuk, lengkap dengan jumlahnya. Ikut ke hasil export.
- Tombol "Compare" ngebandingin dua rancangan dengan beban yang sama, misalnya sebelum dan sesudah ditambah
  Redis. Simpan versi sekarang, ubah diagramnya, terus bandingin; atau pilih dua halaman. Hasilnya bisa disimpan
  jadi gambar buat laporan, atau jadi halaman baru.
- Perannya ditebak dari logo, nama, dan bentuknya. Yang tebakannya salah tinggal diganti.

Angka bawaannya cuma perkiraan kasar, bukan hasil ukur produk aslinya. Ganti pakai angka sistem lu sendiri.
Yang belum ditiru: gangguan jaringan, kayak koneksi yang lambat atau putus-putus.

## Teks jadi diagram

Tempel teks Mermaid atau SQL langsung ke kanvas, atau buka File > Diagram from text (⌘⇧T) untuk lihat
pratinjaunya dulu. File `.mmd`, `.mermaid`, dan `.sql` juga bisa dibuka.

- Mermaid: `flowchart`, `sequenceDiagram`, `classDiagram`, `stateDiagram`, `erDiagram`, `mindmap`,
  dan `gantt`.
- SQL: `CREATE TABLE` beserta primary key dan foreign key-nya.

Sebaliknya, Edit > Copy as Mermaid (⌘⇧M) nyalin diagram jadi teks Mermaid. Tempel di README, dan
GitHub langsung nampilin gambarnya. Posisi, coretan bebas, dan teks lepas nggak ikut.

## File draw.io dan Excalidraw

File > Open, atau seret filenya ke kanvas. Hasilnya jadi dokumen baru; file asli nggak diubah.
Yang belum kebawa: gambar dari URL internet (diganti kotak putus-putus), bentuk khusus library
seperti ikon AWS (jadi kotak biasa), gaya teks campuran dalam satu label, dan isian poligon bebas.

Sebaliknya, File > Export to draw.io atau Export to Excalidraw:

- draw.io: semua halaman ikut. Shape, tabel, swimlane, dan konektornya tetap bisa disunting. Shape yang nggak
  ada di sana, misalnya Gantt chart, masuk sebagai gambar.
- Excalidraw: satu halaman, atau yang lagi dipilih. Di sana cuma ada kotak, elips, dan belah ketupat, jadi
  shape lain masuk sebagai garis yang dikelompokkan.

## Ikut bantu

Susunan kode, cara nambah shape, dan aturan kirim PR ada di [CONTRIBUTING.md](CONTRIBUTING.md).

## Lisensi

[MIT](LICENSE). Asal logo teknologi dan ketentuannya ada di [THIRD_PARTY.md](THIRD_PARTY.md).
