# Coretan

Aplikasi gratis buat bikin diagram di laptop: flowchart, ERD, mind map, Gantt chart, sampai arsitektur
sistem. Tampilannya bisa rapi atau kayak coretan tangan. Jalan tanpa internet dan tanpa akun, dan filenya
tersimpan di laptop lu sendiri.

![Flowchart di Coretan, dengan laci bentuk di kiri dan pengaturan gaya di kanan](docs/utama.png)

## Cocok buat apa

- **Tugas dan skripsi:** flowchart, ERD, use case, kerangka penelitian, mind map.
- **Kerjaan:** proses bisnis (swimlane dan BPMN), struktur organisasi, Gantt chart, timeline.
- **Tim IT:** arsitektur sistem dengan 227 logo teknologi, UML, dan simulasi beban.

Hasilnya bisa disalin langsung ke Word, PowerPoint, atau chat, atau disimpan jadi PDF, PNG, dan SVG.

## Pasang

| | |
| --- | --- |
| **Mac** (macOS 11 ke atas) | [Coretan-mac.dmg](https://github.com/suryamsj/coretan/releases/latest/download/Coretan-mac.dmg) |
| **Windows** (10 dan 11, 64-bit) | [Coretan-windows-setup.exe](https://github.com/suryamsj/coretan/releases/latest/download/Coretan-windows-setup.exe) |

Aplikasinya belum punya sertifikat berbayar dari Apple dan Microsoft, jadi pas pertama kali dibuka sistemnya
bakal ngasih peringatan:

- **Mac:** buka file `.dmg`, seret Coretan ke Applications, terus buka. Kalau ditolak, masuk ke
  **System Settings > Privacy & Security**, terus klik **Open Anyway**.
- **Windows:** kalau muncul "Windows protected your PC", klik **More info > Run anyway**.

Habis itu Coretan memperbarui dirinya sendiri: sekali sehari dia nanya ke GitHub apakah ada versi baru, terus
memasangnya waktu aplikasinya ditutup. Cuma itu yang butuh internet, dan diagram lu nggak pernah dikirim. Bisa
dimatiin di **Settings > Updates**. Versi 0.1.0 belum punya fitur ini, jadi harus diganti manual sekali.

Di Linux, Coretan masih harus dibuat dari kode sumbernya: pasang [Rust](https://rustup.rs) 1.95 ke atas,
download kode ini (**Code > Download ZIP**), terus jalanin `cargo run --release` di foldernya. Linux belum
pernah dicoba langsung. Kalau nemu yang aneh, tolong
[kasih tahu](https://github.com/suryamsj/coretan/issues).

## Mulai pakai

Pas pertama kali dibuka, ada tur singkat yang nunjukin bagian-bagiannya. Turnya bisa diulang dari menu
**Help > Take the tour**. Intinya cuma ini:

1. Tekan **R**, terus tarik di kanvas buat bikin kotak. Klik dua kali kotaknya buat nulis isinya.
2. Tekan **Tab** buat nambah kotak berikutnya yang udah tersambung.
3. Simpan pakai **⌘S**. File `.coretan` tinggal diklik dua kali buat dibuka lagi.

Nggak mau mulai dari nol? Klik **Browse templates**, ada 16 template siap pakai. Bahasanya bisa diganti ke
Indonesia dari menu View. Di Windows dan Linux, ⌘ itu Ctrl.

## Yang bisa dibikin

| | |
| --- | --- |
| ![Gantt chart dengan daftar pekerjaan di panel kanan](docs/gantt.png) | ![ERD dalam mode gelap](docs/erd.png) |
| **Gantt chart.** Batangnya tinggal ditarik, lengkap dengan ketergantungan dan hari kerja. | **ERD.** Kolom ditambah satu-satu, dan relasinya tinggal pilih: one to one, one to many, many to many. |

- **85 bentuk** dalam 6 kategori: dasar, flowchart, proses bisnis (BPMN), data, software/UML, perangkat dan
  jaringan. Bentuk apa pun bisa dikasih logo, atau sekaligus semua lewat Arrange > Add logos by name.
- **Swimlane** yang lajurnya bisa ditambah, dipindah, dan diputar beserta isinya.
- **Relasi UML** kayak inheritance dan composition, dan tulisan di kedua ujung garis.
- **16 template**, dan halaman sendiri juga bisa disimpan jadi template (File > Save page as a template).

### Biar cepat dan rapi

- Garis nempel ke bentuk dan ikut bergerak: lurus, siku, atau lengkung. Garis siku dan lengkung muter sendiri
  kalau ada bentuk lain di jalannya.
- Bikin diagram dari keyboard: Tab nambah bentuk yang tersambung, Shift+Tab nambah di sebelahnya, ⌘+panah
  milih arahnya.
- Rapikan otomatis bentuk yang tersambung, ke bawah (⌘L) atau ke kanan (⌘⇧L).
- Auto layout ala Figma (⌘⇧A): beberapa bentuk dibungkus jadi satu kotak yang isinya selalu berjajar. Seret
  buat ganti urutan, masukin, atau ngeluarin; tahan ⌘ kalau nggak mau masuk.
- Kunci objek (⌘⇧K) biar nggak ikut kegeser.
- Pengaturan khusus tiap diagram punya tab sendiri di panel kanan, terpisah dari gaya umumnya.

### Catatan di tiap halaman

- Panel catatan (⌘J) ada di sebelah diagramnya, buat nulis penjelasan, alasan, atau daftar yang harus dicek.
  Isinya ikut tersimpan di file `.coretan`.
- Judul, tebal (⌘B), miring (⌘I), coret, daftar, daftar bernomor, checklist, kutipan, dan garis pemisah. Pakai
  tombolnya, atau ketik ala Markdown. Tab buat bikin anak daftar.
- Pas di-export ke PDF, catatannya muncul di bawah diagram, dan nyambung ke lembar berikutnya kalau panjang.

### Simpan, bagikan, presentasi

- Salin sebagai gambar (⌘⇧C), tinggal tempel.
- Export ke PDF (semua halaman, A4), PNG, SVG, draw.io, dan Excalidraw.
- Mode presentasi (⌘⇧P): tiap halaman jadi satu slide layar penuh. Tekan S buat munculin isinya satu per satu,
  L buat laser.
- Tautan: bentuk bisa ngarah ke halaman lain atau alamat web, dan bisa diklik pas presentasi.
- File yang terakhir dibuka ada di File > Open recent, dan di kanvas yang masih kosong.
- Yang belum disimpan tetap dicadangkan, jadi balik lagi kalau aplikasinya ketutup tiba-tiba.
- Pas dibuka lagi, Coretan langsung nampilin diagram dan halaman yang terakhir lu buka.
- Kelupaan nyimpen? Diagram yang ditutup tanpa pernah di-save masih bisa diambil lagi selama 30 hari lewat
  File > Recover unsaved.
- Riwayat versi (File > Version history): Coretan nyimpen versi lama tiap lu save dan tiap beberapa menit
  selama dikerjain. Lihat dulu gambarnya, baru balik ke versi itu.

### Tampilan

- Enam tema, masing-masing terang dan gelap, atau ikut sistem (Settings, ⌘,).
- Bahasa Inggris atau Indonesia.
- Laci semua bentuk dibuka pakai ⌘B. Panel gaya muncul sendiri kalau ada yang dipilih.
- Cari teks di semua halaman (⌘F).

## Simulasi beban

![Simulasi toko online: PostgreSQL dan API pesanan kewalahan di 600 request per detik](docs/simulasi.png)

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

## Dikerjain bareng AI

Claude dan AI agent lain yang dukung MCP bisa ngegambar langsung di diagram yang lagi lu buka. Misalnya: "baca
kode project ini, terus gambarin arsitekturnya di Coretan", atau "cari titik macet di sistem ini".

1. Buka **Settings > AI agents**, terus nyalain.
2. Salin perintahnya ke terminal (buat Claude Code), atau salin pengaturannya ke aplikasi AI lain.
3. Biarin Coretan kebuka, terus minta AI-nya mulai.

Agent bisa baca isi halaman, bikin dan ngubah bentuk, ngerapiin, jalanin simulasi beban, dan lihat gambar
hasilnya. Yang lu kunci nggak bakal diubah, dan dia nggak bisa nyimpen atau buka file. Semua perubahannya bisa
di-undo, dan versi sebelum AI mulai ikut kesimpen di riwayat.

Fitur ini mati dari awal, dan cuma aplikasi di laptop lu yang bisa nyambung. Tapi isi diagram yang dibaca agent
bisa dikirim ke penyedia AI yang lu pakai.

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

Nemu bug atau punya usul? Buka [issue](https://github.com/suryamsj/coretan/issues), nggak harus bisa ngoding.

Coretan ditulis 100% pakai Rust (egui). Susunan kode, cara nambah bentuk, dan aturan kirim PR ada di
[CONTRIBUTING.md](CONTRIBUTING.md).

## Lisensi

[MIT](LICENSE). Asal logo teknologi dan ketentuannya ada di [THIRD_PARTY.md](THIRD_PARTY.md).
