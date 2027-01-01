# Ikut bantu Coretan

Makasih udah mampir. Lapor bug, usul fitur, atau kirim kode, semuanya boleh.

## Mulai

Butuh [Rust](https://rustup.rs) 1.95 ke atas.

    cargo run               # jalanin
    cargo test              # tes, plus screenshot ke target/shots
    cargo fmt
    cargo clippy --all-targets
    ./bundle.sh             # bikin dist/Coretan.app (macOS)

Gambar di README dibuat ulang pakai `cargo test readme_pictures -- --ignored`. Jalanin kalau tampilannya
berubah.

## Lapor bug

Buka issue, sebutin sistem operasinya, langkah buat ngulanginnya, dan apa yang lu harapkan.
Kalau bug-nya soal file tertentu, lampirkan filenya (pastiin isinya boleh dibagi).

## Kirim kode

1. Bikin branch dari `main`, misalnya `fix/panah-putus`.
2. Perbaikan bug sebaiknya bawa tes yang gagal sebelum diperbaiki.
3. Pastiin `cargo fmt`, `cargo clippy --all-targets`, dan `cargo test` bersih.
4. Kalau ngubah tampilan, lihat `target/shots` dan tempel gambarnya di PR.
5. Satu PR satu urusan. Buat perubahan besar, buka issue dulu biar arahnya cocok.

Tulisan di aplikasi ditulis dalam bahasa Inggris lewat `tr("...")` atau `trf("... {}", &[&nilai])`, terus
terjemahannya ditambah di `src/lang/indonesian.rs`. Tes bakal gagal kalau ada yang kelupaan. Komentar kode
pakai bahasa Indonesia. Komentar cukup
buat menjelaskan alasan, bukan mengulang isi kodenya.

## Susunan kode

| Modul | Isi | Boleh pakai |
| --- | --- | --- |
| `domain` | Dokumen, elemen, katalog shape dan logo, geometri, tata letak otomatis, mesin simulasi | - |
| `command` | Daftar perintah, shortcut, susunan menu | - |
| `lang` | Bahasa antarmuka dan terjemahannya | - |
| `render` | Elemen jadi garis dan teks, efek coretan, font | `domain` |
| `editor` | Pilihan, undo, halaman, clipboard, zoom | `domain`, `render`, `lang` |
| `formats` | Baca draw.io, Excalidraw, Mermaid, dan SQL; tulis semuanya kecuali SQL, plus SVG, PNG, dan PDF | `domain`, `render`, `lang` |
| `templates` | Diagram contoh | `domain`, `formats`, `lang` |
| `platform` | Menu native, file yang dibuka dari luar, file cadangan, riwayat versi, template buatan sendiri | `domain`, `command`, `lang` |
| `agent` | Server MCP: pesannya, daftar alatnya, dan sambungan lokal ke jendela Coretan. Alatnya dikerjakan di `app/agents` | - |
| `ui` | Tema, ikon, tombol | `domain`, `render`, `lang` |
| `app` | Merangkai semuanya: kanvas, panel, dialog, file | semua |

Batas ini dijaga tes `layers_only_depend_inwards`. Kalau tesnya gagal, biasanya kodenya
perlu pindah tempat, bukan aturannya yang dilonggarin.

Kanvas dan export memakai daftar gambar yang sama dari `render`, jadi hasilnya selalu sama.

## Nambah shape

1. Tambah satu baris di tabel `shapes!` di `src/domain/shape/mod.rs`: nama, label, kategori,
   ukuran bawaan (kelipatan 20), dan fungsi gambarnya.
2. Tulis fungsi gambarnya di file kategori yang cocok, misalnya `infra.rs`. Pakai `Figure::new`
   kalau teksnya di dalam, `Figure::icon` kalau teksnya di bawah.
3. Kalau draw.io punya padanannya, daftarin namanya di `exact_kind` (`src/formats/drawio/mod.rs`).
4. Jalanin `cargo test`, lalu lihat `target/shots/shapes.png`.

Palet, ikon, export, dan sambungan konektor langsung ikut. Nama variannya tersimpan di file
`.coretan`, jadi jangan diganti setelah dirilis. Naikkan `FORMAT_VERSION` juga, supaya versi
lama kasih pesan yang jelas waktu membuka file baru.

## Nambah logo

Tambah satu baris di `src/domain/brand/marks.rs`, di kelompok yang cocok. Ambil jalurnya dari
[Simple Icons](https://simpleicons.org) biar lisensinya jelas. `id`-nya tersimpan di file `.coretan`, jadi
jangan diganti. Kalau namanya juga kata biasa ("Go", "Render"), masukin ke `COMMON` di `mod.rs` supaya
nggak salah tebak.

## Nambah perintah menu

Tambah varian di `Command` (`src/command.rs`), isi `label` dan `shortcut`, tambah terjemahannya, taruh di `MENUS`,
lalu tangani di `src/app/commands.rs`. Menu macOS, Windows, dan menu cadangan ikut sendiri.

## Nambah template

Tambah fungsi di `src/templates/study.rs`, `work.rs`, atau `system.rs` (yang siap disimulasikan), lalu daftarin di `ALL` (`mod.rs`). Yang bentuknya
alur paling gampang ditulis sebagai teks Mermaid lewat `from_text`; yang posisinya khusus pakai `Board`.
Isinya ditulis dua bahasa pakai `pick("Inggris", "Indonesia")`. Hasilnya kelihatan di `target/shots/template-*.png` setelah `cargo test`.

## Bikin rilis

1. Naikkan `version` di `Cargo.toml`, jalanin `cargo check`, dan perbarui `packaging/catatan-rilis.md`.
2. Setelah masuk `main`, kirim tag-nya: `git tag v0.2.0 && git push origin v0.2.0`.

GitHub Actions (`.github/workflows/rilis.yml`) ngetes, bikin paket Mac dan Windows, terus nerbitinnya di
Releases. Tiap PR juga dibikinin paketnya, ada di Artifacts.

Rilisnya juga memuat `update.json`, yang dibaca Coretan di laptop orang buat tahu ada versi baru
(`src/platform/update`). Jadi begitu terbit, semua yang sudah terpasang ikut pindah ke versi itu. Nama filenya
jangan diganti.

## Lisensi

Kontribusi lu dirilis dengan [lisensi MIT](LICENSE), sama seperti proyek ini.
