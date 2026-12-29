<h1 align="center">AnywhereMCP</h1>

<p align="center"><img src="docs/logo-400.png" alt="Logo AnywhereMCP" width="150" height="150"></p>

<p align="center"><strong>Kode dari mana saja. Tetap pegang kendali.</strong></p>

<p align="center">
  Gateway MCP self-hosted untuk asisten AI jarak jauh. Setiap klien mendapat token sendiri dengan cakupan terbatas, aturan tool menentukan apa yang boleh jalan langsung atau menunggu pemilik, dan checkout Anda tetap di host.
</p>

<p align="center">
  <a href="https://github.com/farrashaykar/AnywhereMCP/actions/workflows/checks.yml"><img src="https://img.shields.io/github/actions/workflow/status/farrashaykar/AnywhereMCP/checks.yml?branch=main&style=flat-square&label=checks&logo=github" alt="Status Checks"></a>
  <a href="https://github.com/farrashaykar/AnywhereMCP/releases"><img src="https://img.shields.io/github/v/release/farrashaykar/AnywhereMCP?style=flat-square&label=release&color=4f8cff" alt="Rilis terbaru"></a>
  <a href="https://www.npmjs.com/package/anywheremcp"><img src="https://img.shields.io/npm/v/anywheremcp?style=flat-square&label=npm&color=cb3837&logo=npm" alt="Paket npm"></a>
  <a href="https://mcpservers.org/servers/farrashaykar/anywheremcp"><img src="https://mcpservers.org/badge.svg" alt="Terdaftar di mcpservers.org"></a>
  <a href="https://glama.ai/mcp/servers/farrashaykar/AnywhereMCP"><img src="https://glama.ai/mcp/servers/farrashaykar/AnywhereMCP/badges/score.svg" alt="AnywhereMCP di Glama"></a>
  <a href="https://toolindex.org/tools/anywheremcp/"><img src="https://toolindex.org/badges/anywheremcp.svg" alt="Listed in ToolIndex"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/farrashaykar/AnywhereMCP?style=flat-square&label=license&color=1a7f5a" alt="Lisensi MIT"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-stable-dea584?style=flat-square&logo=rust&logoColor=white" alt="Rust stable"></a>
</p>

<p align="center">
  <a href="README.md">English</a> | <strong>Bahasa Indonesia</strong>
</p>

<p align="center"><img src="docs/overview.png" alt="Ringkasan konsol AnywhereMCP dengan permintaan tulis yang menunggu, pratinjau diff, dan fakta gateway" width="100%"></p>

## Kenapa AnywhereMCP

Asisten jarak jauh berguna sampai ia butuh akses ke checkout Anda. Memberi agen hosted sebuah shell di laptop bukanlah tukar-menukar yang menarik. AnywhereMCP menaruh gerbang sempit yang tercatat di depan workspace: satu token per klien, aturan tool yang eksplisit, persetujuan manusia saat aturan meminta, dan catatan tentang apa yang terjadi.

- [Audit repositori](docs/AUDIT.md): inventaris fitur, celah, dan perbaikan yang sudah masuk sejak baseline.
- [Arsitektur](docs/ARCHITECTURE.md): batas kepercayaan dan alur data.
- [Analisis pesaing](docs/COMPETITOR-ANALYSIS.md): perbandingan berbasis sumber resmi dengan Obot, Docker MCP Gateway, IBM ContextForge, Bifrost, dan Composio.
- [Evaluasi](docs/EVALUATION.md): angka terukur yang terikat ke commit dan run CI, dengan JSON mentah di `docs/evaluation/`. Angka yang lemah tetap ada di tabel; perbaikannya masuk ke produk atau tes.

## Bagaimana permintaan diputuskan

<p align="center"><img src="docs/decision-flow.svg" alt="Diagram alur: klien AI mengirim panggilan tool dengan token Bearer, gateway memeriksa token dan kebijakan, lalu mengizinkan, meminta persetujuan pemilik, atau menolak panggilan" width="100%"></p>

Setiap panggilan membawa token agen. Gateway memeriksa masa berlaku token, cakupan koneksi, dan aturan tool sebelum apa pun berjalan. `Allow` jalan langsung, `Ask` menunggu satu keputusan pemilik, dan `Deny` berhenti sebelum ada efek samping. Keputusan yang sama terlihat di konsol, CLI, dan kanal persetujuan yang aktif.

## Isi utama

| Area | Fungsinya | Mulai di sini |
| --- | --- | --- |
| Akses terbatas | Token Bearer per klien dengan masa berlaku, mode akses, cakupan tool atau job, batas bersama, dan batas konkurensi. Job eksekusi mulai ditolak sampai pemilik mendaftarkan perintah tetap dan mengubah aturannya. | [Akses dan persetujuan](docs/access.md) |
| Persetujuan pemilik | Permintaan dengan aturan Ask menunggu di konsol atau CLI, atau masuk lewat Telegram, WhatsApp Business, webhook bertanda tangan, atau ntfy. Keputusan pertama menang. Agen tidak bisa menyetujui permintaannya sendiri. | [Kanal persetujuan](docs/approvals.md) |
| Memori antar sesi | Catatan dan handoff disimpan di database SQLite privat dengan pencarian kata kunci, semantik, atau hibrida dan model lokal opsional. Chat tetap di tab browser Anda. | [Model dan memori](docs/models.md) |
| Job dan integrasi | Job berurutan dengan jadwal manual atau interval, konektor SQLite atau repositori yang sempit, Rust SDK, adapter HTTP tetap, dan desktop virtual Linux opsional. | [Job dan alur kerja](docs/workflows.md), [Konektor](docs/integrations.md) |

## Instalasi

| Platform | Jalur | Catatan |
| --- | --- | --- |
| Linux x86-64 | Installer satu baris, bundel rilis, atau npm | Live di `v1.0.2`. glibc 2.39 atau lebih baru, SHA-256 diverifikasi |
| Windows x86-64, macOS (Apple Silicon dan Intel), Linux ARM64 | npm, binary rilis, atau build dari sumber | Aset rilis tersedia di `v1.0.2`; build sumber diuji di CI pada lima target |

### npm (semua platform yang didukung)

```sh
npm i -g anywheremcp
```

Wrapper `anywheremcp` (Node.js 18 atau lebih baru) mengunduh binary rilis terverifikasi untuk Windows x86-64, macOS Apple Silicon, macOS Intel, Linux x86-64, atau Linux ARM64, memeriksa SHA-256 terhadap manifes rilis, lalu mengaktifkannya. Gateway-nya sendiri binary native; Node.js hanya dibutuhkan untuk installer. Pakai `--no-dashboard` di server headless.

### Linux x86-64

```sh
curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-web.sh | sh
```

Skrip mengunduh bundel rilis terbaru, memverifikasi SHA-256 terhadap manifes rilis, dan memasang `anywheremcp` ke `~/.local/bin`. Tambahkan direktori itu ke `PATH` jika belum ada. Konsol dan asetnya sudah tertanam; tidak ada proses Node.js saat runtime. Rollback dan setup systemd ada di [Instalasi Linux](docs/linux.md).

Mau unduh manual? Ambil bundel dari [Releases](https://github.com/farrashaykar/AnywhereMCP/releases/latest), verifikasi manifes bertanda tangan dengan langkah di [Instalasi Linux](docs/linux.md), lalu jalankan `./install.sh` dari bundel yang sudah diekstrak.

### Build dari sumber

Pakai Rust stable terbaru dengan Cargo, compiler C untuk SQLite bawaan, dan Node.js 24 dengan npm. Build dasbor terlebih dahulu; Cargo menanam aset itu ke executable.

```sh
npm ci --prefix web
npm run build --prefix web
cargo build --locked --release
```

Binary ada di `target/release/anywheremcp` (atau `anywheremcp.exe` di Windows). Pemeriksaan lokal ada di [CONTRIBUTING.md](CONTRIBUTING.md); matriks CI ada di [kompatibilitas](docs/COMPATIBILITY.md).

## Mulai cepat

> [!TIP]
> Pakai direktori baru untuk percobaan, dan jalankan percobaan pertama di checkout sekali pakai.

```sh
mkdir -p "$HOME/anywheremcp-trial"
echo 'Hello from the workspace' > "$HOME/anywheremcp-trial/hello.txt"
anywheremcp init "$HOME/anywheremcp-trial"
anywheremcp start
```

`start` mencetak URL konsol (`http://127.0.0.1:8932/`) dan membukanya jika ada terminal yang terpasang. Di terminal kedua, cetak kunci pemilik:

```sh
anywheremcp admin-key
```

1. Masuk ke konsol dengan kunci itu. Kunci yang sama adalah satu baris di `admin.key` dalam direktori state bawaan `~/.anywheremcp`.
2. Buka **Connections** dan tambah agen. Biarkan bawaan read-only, 60 menit untuk tes ini. Salin token agen baru selama masih terlihat.
3. Di klien yang mendukung Streamable HTTP dan kredensial Bearer, isi endpoint `http://127.0.0.1:8931/mcp` dan kirim token agen di header `Authorization`. Jangan taruh kunci pemilik di pengaturan klien.
4. Minta klien memanggil `read_file` dengan `{"path":"hello.txt"}`. Tinjau permintaan di **Approvals** dan pilih **Approve once**.
5. Minta agen yang sama memanggil `approval_resume` dengan ID permintaan yang dikembalikan. Hasilnya berisi teks file dan revisi SHA-256.
6. Cabut token di **Connections** dan hentikan gateway dengan Ctrl+C.

Untuk klien stdio lokal, jalankan binary yang sama dengan argumen `stdio`, `AMCP_HOME` yang sama, dan token agen di `AMCP_TOKEN`. Daemon harus sudah berjalan. Pakai `start --no-dashboard` untuk mengatur gateway lewat CLI tanpa menyajikan konsol.

## Cara pakai

### Konsol

Konsol lokal di `http://127.0.0.1:8932/` mencakup Connections, Approvals, Policies, Memory, Chat, Workflows, Models, Activity, dan Settings. **Pause access** memblokir panggilan baru dan menghapus persetujuan. **kill switch** mencabut semua token, membatalkan job terkelola, menghentikan desktop virtual, dan menonaktifkan jadwal, kanal, serta konektor native. Kuncinya bertahan setelah restart. Langkah pemulihan ada di [Akses dan persetujuan](docs/access.md#emergency-stop).

<p align="center"><img src="docs/approvals.png" alt="Antrean persetujuan di konsol lokal dengan diff tulis yang menunggu dan permintaan job terdaftar" width="100%"></p>

### CLI

Jalankan `anywheremcp --help` untuk perintah yang dikelompokkan: Setup, Daily, Access, dan Advanced.

```sh
anywheremcp status
anywheremcp approvals
anywheremcp approve <request-id>
anywheremcp issue reviewer --read-only --minutes 15
anywheremcp revoke <agent-id>
```

`issue` membuat token dengan cakupan yang diminta. `--no-lease` menghapus masa berlaku; pakai hanya jika Anda mengelola pencabutan sendiri.

### Hubungkan klien

| Klien | Endpoint | Kredensial |
| --- | --- | --- |
| Klien stdio lokal | `anywheremcp stdio` | `AMCP_TOKEN` |
| Klien Streamable HTTP lokal | `http://127.0.0.1:8931/mcp` | Token agen Bearer |
| Klien HTTP jarak jauh | Hostname HTTPS Anda ditambah `/mcp` | Token agen Bearer |
| Pemilik | `http://127.0.0.1:8932/` atau CLI | Kunci pemilik |

Kedua listener terikat ke loopback secara bawaan. Klien jarak jauh mencapai listener MCP lewat tunnel yang Anda kendalikan; API pemilik tetap lokal. Lihat [Hubungkan klien](docs/access.md) untuk pendaftaran tunnel, rute OAuth, dan cakupan token, serta [Opsi deployment](docs/DEPLOYMENT.md) untuk setup VPS.

### Persetujuan di luar meja

Buka **Approvals** lalu tab **Channels** untuk menghubungkan [Telegram atau WhatsApp Business](docs/approvals.md). Kanal mulai dalam keadaan nonaktif. Webhook bertanda tangan dan ntfy juga tersedia. Keputusan pertama menang di konsol, CLI, dan kanal; penulisan dan job tetap ditinjau secara lokal.

### Lainnya

| Tugas | Mulai di sini |
| --- | --- |
| Tinjau perubahan | Pilih **Compare versions** pada permintaan tulis. Aktifkan pemulihan file di **Activity** sebelum perubahan jika Anda butuh rollback. |
| Serahkan pekerjaan ke agen lain | Simpan handoff di **Memory**. Biarkan klien berikutnya memanggil `handoff_read`. |
| Cari catatan berdasarkan makna | [Pilih model embedding](docs/models.md) lalu pakai pencarian semantik atau hibrida. |
| Chat dengan model lokal | Pilih model chat dan aktifkan memori atau saran tool per percakapan. |
| Jalankan build berulang | [Daftarkan job](docs/workflows.md), atur urutannya, lalu pilih run manual atau interval. |
| Baca tampilan laporan | [Aktifkan konektor](docs/integrations.md) untuk tampilan SQLite atau repositori. |
| Kendalikan aplikasi uji | Jalankan [desktop virtual](docs/desktop.md) dan ambil kendali saat perlu. |
| Perluas gateway | Pakai [Rust SDK](sdk/README.md) atau adapter tetap. |

## Batas dan deployment

Build ini melayani satu pemilik dan satu checkout tepercaya. Gateway menerima permintaan POST Streamable HTTP di loopback dan mendukung proxy HTTPS terpisah yang dikelola operator. Biarkan konsol di loopback. Proyek ini tidak mengoperasikan relay publik. Lihat [Opsi deployment](docs/DEPLOYMENT.md).

| Batas | Bawaan |
| --- | --- |
| Agen bersamaan | 8 |
| Panggilan tool bersamaan | 8 |
| Permintaan HTTP berjalan | 8 |
| Body permintaan | 256 KiB, permintaan lebih besar mendapat HTTP 413 |
| Daftar direktori | 500 entri |
| Pembacaan teks | 128 KiB |
| Memori bersama | 10.000 catatan |
| Log aktivitas | 1.000 event terbaru |

[Reliability](docs/RELIABILITY.md) mencantumkan batas dan tesnya.

<details>
<summary>Diagram arsitektur: klien, gateway, dan host</summary>
<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/architecture-dark.svg"><img src="docs/architecture-light.svg" alt="Diagram arsitektur: asisten berbasis web dan klien MCP lokal terhubung ke gateway AnywhereMCP, yang membuka workspace tepercaya, direktori state privat, dan layanan opsional di host." width="100%"></picture></p>
</details>

## Dokumentasi

| Mulai | Pelajari lebih dalam | Bukti dan kepercayaan |
| --- | --- | --- |
| [Demo offline](docs/index.html) (buka dari salinan yang sudah diekstrak)<br>[Instalasi Linux](docs/linux.md)<br>[Hubungkan klien](docs/access.md)<br>[Kanal persetujuan](docs/approvals.md) | [Arsitektur](docs/ARCHITECTURE.md)<br>[Model dan memori](docs/models.md)<br>[Job dan alur kerja](docs/workflows.md)<br>[Konektor dan integrasi](docs/integrations.md)<br>[Desktop virtual](docs/desktop.md) | [Evaluasi](docs/EVALUATION.md)<br>[Reliability](docs/RELIABILITY.md)<br>[Metodologi performa](docs/PERFORMANCE.md)<br>[Keamanan](SECURITY.md)<br>[Audit](docs/AUDIT.md) dan [analisis pesaing](docs/COMPETITOR-ANALYSIS.md) |
| [Opsi deployment](docs/DEPLOYMENT.md) | [Roadmap](docs/ROADMAP.md) | [Kompatibilitas](docs/COMPATIBILITY.md)<br>[Changelog](CHANGELOG.md) |

## Kontribusi

[Buka issue atau ajukan perubahan](CONTRIBUTING.md). Maintainer meninjau pull request sebelum merge.

## Lisensi dan kredit

Hak cipta (c) 2026 kontributor AnywhereMCP. Kode dan dokumentasi asli proyek tersedia di bawah [MIT](LICENSE), termasuk untuk penggunaan komersial. Pertahankan pemberitahuan hak cipta dan izin di salinan atau bagian substansial perangkat lunak. Komponen pihak ketiga memakai lisensinya masing-masing.

Kami mendukung usaha kecil dan menengah (UKM) serta inisiatif sosial. Kami hanya mengundang perusahaan besar untuk mempertimbangkan sponsor sukarela.

[Sponsor korporat](SPONSORS.md) | [Panduan merek](BRANDING.md)

<p align="center">
  <a href="README.md">English</a> | <a href="README.id.md">Bahasa Indonesia</a>
</p>
