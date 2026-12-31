<h1 align="center">AnywhereMCP</h1>

<p align="center"><img src="docs/logo-400.png" alt="Logo AnywhereMCP" width="150" height="150"></p>

<p align="center"><strong>Kode dari mana saja. Tetap pegang kendali.</strong></p>

<p align="center">
  Gateway MCP self-hosted untuk asisten AI jarak jauh. Setiap klien mendapat token sendiri dengan cakupan terbatas, aturan tool menentukan apa yang boleh jalan langsung atau menunggu pemilik, dan checkout Anda tetap di host.
</p>

<p align="center">
  <a href="https://github.com/farrashaykar/AnywhereMCP/actions/workflows/checks.yml"><img src="https://img.shields.io/github/actions/workflow/status/farrashaykar/AnywhereMCP/checks.yml?branch=main&style=flat-square&label=checks&logo=github" alt="Status Checks"></a>
  <a href="https://github.com/farrashaykar/AnywhereMCP/releases"><img src="https://img.shields.io/github/v/release/farrashaykar/AnywhereMCP?style=flat-square&label=release&color=4f8cff" alt="Rilis terbaru"></a>
  <a href="https://github.com/farrashaykar/AnywhereMCP/stargazers"><img src="https://img.shields.io/github/stars/farrashaykar/AnywhereMCP?style=flat-square&label=stars&color=4f8cff" alt="Bintang GitHub"></a>
  <a href="https://www.npmjs.com/package/anywheremcp"><img src="https://img.shields.io/npm/v/anywheremcp?style=flat-square&label=npm&color=cb3837&logo=npm" alt="Paket npm"></a>
  <a href="https://www.npmjs.com/package/anywheremcp"><img src="https://img.shields.io/npm/dm/anywheremcp?style=flat-square&label=downloads&color=cb3837&logo=npm" alt="Unduhan npm"></a>
  <a href="https://registry.modelcontextprotocol.io/v0.1/servers?search=io.github.farrashaykar%2Fanywheremcp"><img src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fregistry.modelcontextprotocol.io%2Fv0.1%2Fservers%2Fio.github.farrashaykar%252Fanywheremcp%2Fversions%2Flatest&query=%24.server.version&label=MCP%20Registry&color=4f8cff&style=flat-square" alt="Versi MCP Registry"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/farrashaykar/AnywhereMCP?style=flat-square&label=license&color=1a7f5a" alt="Lisensi MIT"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-stable-dea584?style=flat-square&logo=rust&logoColor=white" alt="Rust stable"></a>
</p>

<p align="center">
  <a href="https://mcpservers.org/servers/farrashaykar/anywheremcp"><img src="https://mcpservers.org/badge.svg" alt="Terdaftar di mcpservers.org"></a>
  <a href="https://glama.ai/mcp/servers/farrashaykar/AnywhereMCP"><img src="https://glama.ai/mcp/servers/farrashaykar/AnywhereMCP/badges/score.svg" alt="AnywhereMCP di Glama"></a>
  <a href="https://toolindex.org/tools/anywheremcp/"><img src="https://toolindex.org/badges/anywheremcp.svg" alt="Listed in ToolIndex" height="20" width="156"></a>
  <a href="https://mcptoplist.com/server/io.github.farrashaykar%2Fanywheremcp"><img src="https://mcptoplist.com/badge/io.github.farrashaykar%2Fanywheremcp.svg" alt="MCP Toplist: Top 5% server MCP"></a>
  <a href="https://aihot0818.com/tool/farrashaykar-anywheremcp/?ref=badge"><img src="https://img.shields.io/badge/Featured%20on-AI%20Hot%20List-6366f1?style=flat-square&labelColor=111827" alt="Unggulan di AI Hot List"></a>
  <a href="https://upstar.dev/r/farrashaykar/AnywhereMCP"><img src="https://upstar.dev/badge/farrashaykar/AnywhereMCP.svg" alt="Upstar: bintang bertambah minggu ini" height="20"></a>
  <a href="https://trendoday.com/github/repo/farrashaykar/anywheremcp"><img src="https://trendoday.com/badge/github/repo/farrashaykar/anywheremcp.svg?size=s&style=flat" alt="Trendoday: peringkat terbaik #21 di Rising, 26 Des 2026" height="20"></a>
</p>

<p align="center">
  <a href="README.md">English</a> | <strong>Bahasa Indonesia</strong>
</p>

<p align="center"><img src="docs/overview.png" alt="Ringkasan konsol AnywhereMCP dengan permintaan tulis yang menunggu, pratinjau diff, dan fakta gateway" width="100%"></p>

> [!IMPORTANT]
> Branch v2.0.0 menghapus konsol browser, PWA, dan tray Python. Gateway hanya menyajikan `/mcp` dan owner API loopback; konsol Svelte berjalan di aplikasi desktop pada `desktop/`. Paket npm dan rilis `v1.0.2` yang live masih berisi konsol browser lama sampai beta v2.0.0 dirilis.

## Kenapa AnywhereMCP

Asisten jarak jauh berguna sampai ia butuh akses ke checkout Anda. Memberi agen hosted sebuah shell di laptop bukanlah tukar-menukar yang menarik. AnywhereMCP menaruh gerbang sempit yang tercatat di depan workspace: satu token per klien, aturan tool yang eksplisit, persetujuan manusia saat aturan meminta, dan catatan tentang apa yang terjadi.

- [Panduan mulai untuk yang belum terbiasa dengan terminal](docs/getting-started.id.md): langkah sederhana untuk instalasi, koneksi pertama, pengaturan klien, persetujuan dan solusi masalah. Tersedia juga dalam [English](docs/getting-started.md).
- [Audit repositori](docs/AUDIT.md): inventaris fitur, celah, dan perbaikan yang sudah masuk sejak baseline.
- [Arsitektur](docs/ARCHITECTURE.md): batas kepercayaan dan alur data.
- [Analisis pesaing](docs/COMPETITOR-ANALYSIS.md): perbandingan berbasis sumber resmi dengan Obot, Docker MCP Gateway, IBM ContextForge, Bifrost, dan Composio.
- [Evaluasi](docs/EVALUATION.md): angka terukur yang terikat ke commit dan run CI, dengan JSON mentah di `docs/evaluation/`. Angka yang lemah tetap ada di tabel; perbaikannya masuk ke produk atau tes.

## Diuji secara terbuka

| Bukti | Yang dibuktikan | Sumber mentah |
| --- | --- | --- |
| Uji gateway langsung, Windows 10 (i3-7020U, RAM 7,9 GB), 2026-12-29 | 25/25 pemeriksaan lulus: pembuatan token, aturan bawaan Allow/Ask/Deny, persetujuan dan penolakan, pratinjau dan pemulihan tulis, perubahan kebijakan, pause dan resume, kill switch dan unlock, workspace tidak berubah | [Daftar periksa](docs/evaluation/2026-12-29-live-windows.md) |
| Run Checks otomatis `52578078454` (verify Linux, `dfc4a89`) | 41 tes unit Rust, 20 tes integrasi, dan tes reverse tunnel baru lulus; tes kanal konsol juga lulus. Tes tunnel mencakup relay TLS dan gateway nyata sebagai dua proses: pairing, panggilan tool publik, resume persetujuan, owner API 404, penolakan pemakaian ulang kode, sambung ulang setelah relay restart, kill switch, disconnect dan forget | `tests/tunnel.py`, `tests/integration.py`, `tests/clients.py` |
| Setup kanal di konsol | Field Telegram, WhatsApp, webhook, dan ntfy bisa diisi di **Approvals → Channels**; nilai masuk `service.env` privat, tidak pernah dikembalikan ke konsol, field salah ditolak, dan clear menonaktifkan kanal. Dicakup oleh `test_channel_config_saved_privately` dan tes kanal Playwright di run `52578078454` | `tests/integration.py`, `tests/clients.py` |
| Suite evaluasi | Waktu mulai, latensi tool, konkurensi, dan memori yang terikat ke commit dan run CI; angka lemah tetap di tabel | [Evaluasi](docs/EVALUATION.md), JSON mentah di `docs/evaluation/` |
| Daftar periksa keamanan | Owner API loopback, mode kunci privat, CSP dan navigasi, allowlist tray dan IPC, aturan spawn, batas tunnel | [SECURITY.md](SECURITY.md) |

## Bagaimana permintaan diputuskan

<p align="center"><img src="docs/decision-flow.svg" alt="Diagram alur: klien AI mengirim panggilan tool dengan token Bearer, gateway memeriksa token dan kebijakan, lalu mengizinkan, meminta persetujuan pemilik, atau menolak panggilan" width="100%"></p>

Setiap panggilan membawa token agen. Gateway memeriksa masa berlaku token, cakupan koneksi, dan aturan tool sebelum apa pun berjalan. `Allow` jalan langsung, `Ask` menunggu satu keputusan pemilik, dan `Deny` berhenti sebelum ada efek samping. Keputusan yang sama terlihat di konsol, CLI, dan kanal persetujuan yang aktif.

## Isi utama

| Area | Fungsinya | Mulai di sini |
| --- | --- | --- |
| Akses terbatas | Token Bearer per klien dengan masa berlaku, mode akses, cakupan tool atau job, batas bersama, dan batas konkurensi. Job eksekusi mulai ditolak sampai pemilik mendaftarkan perintah tetap dan mengubah aturannya. | [Akses dan persetujuan](docs/access.md) |
| Persetujuan pemilik | Permintaan dengan aturan Ask menunggu di konsol atau CLI, atau masuk lewat Telegram, WhatsApp Business, webhook bertanda tangan, atau ntfy. Keputusan pertama menang. Agen tidak bisa menyetujui permintaannya sendiri. | [Kanal persetujuan](docs/approvals.md) |
| Memori antar sesi | Catatan dan handoff disimpan di database SQLite privat dengan pencarian kata kunci, semantik, atau hibrida dan model lokal opsional. Chat tetap di konsol desktop. | [Model dan memori](docs/models.md) |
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

Wrapper `anywheremcp` (Node.js 18 atau lebih baru) mengunduh binary rilis terverifikasi untuk Windows x86-64, macOS Apple Silicon, macOS Intel, Linux x86-64, atau Linux ARM64, memeriksa SHA-256 terhadap manifes rilis, lalu mengaktifkannya. Gateway-nya sendiri binary native; Node.js hanya dibutuhkan untuk installer. `--no-dashboard` tetap diterima sebagai alias no-op untuk skrip lama; gateway v2.0.0 tidak pernah menyajikan dashboard browser.

### Linux x86-64

```sh
curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-web.sh | sh
```

Skrip mengunduh bundel rilis terbaru, memverifikasi SHA-256 terhadap manifes rilis, dan memasang `anywheremcp` ke `~/.local/bin`. Tambahkan direktori itu ke `PATH` jika belum ada. Tidak ada proses Node.js saat runtime. Rilis `v1.0.2` masih menanam konsol browser; build sumber v2.0.0 hanya menyajikan API MCP dan owner. Rollback dan setup systemd ada di [Instalasi Linux](docs/linux.md).

Mau unduh manual? Ambil bundel dari [Releases](https://github.com/farrashaykar/AnywhereMCP/releases/latest), verifikasi manifes bertanda tangan dengan langkah di [Instalasi Linux](docs/linux.md), lalu jalankan `./install.sh` dari bundel yang sudah diekstrak.

### Build dari sumber

Gateway butuh Rust stable terbaru dengan Cargo dan compiler C untuk SQLite bawaan. Node.js 24 dengan npm hanya dibutuhkan untuk build konsol desktop Svelte di `web/`.

```sh
cargo build --locked --release
```

Binary ada di `target/release/anywheremcp` (atau `anywheremcp.exe` di Windows). Untuk build aplikasi desktop Tauri juga:

```sh
npm ci --prefix web
npm run build --prefix web
cargo build --manifest-path desktop/src-tauri/Cargo.toml --release --locked
```

Catatan build desktop ada di [desktop/README.md](desktop/README.md). Pemeriksaan lokal ada di [CONTRIBUTING.md](CONTRIBUTING.md); matriks CI ada di [kompatibilitas](docs/COMPATIBILITY.md).

## Mulai cepat

> [!TIP]
> Pakai direktori baru untuk percobaan, dan jalankan percobaan pertama di checkout sekali pakai.

```sh
mkdir -p "$HOME/anywheremcp-trial"
echo 'Hello from the workspace' > "$HOME/anywheremcp-trial/hello.txt"
anywheremcp init "$HOME/anywheremcp-trial"
anywheremcp start
```

`start` mencetak URL owner API (`http://127.0.0.1:8932/api`) dan tidak membuka browser. Di terminal kedua, cetak kunci pemilik dan terbitkan token percobaan:

```sh
anywheremcp admin-key
anywheremcp issue trial --read-only --minutes 60
```

1. Salin token yang dicetak `issue`. Token hanya ditampilkan sekali. Kunci pemilik adalah satu baris di `admin.key` dalam direktori state bawaan `~/.anywheremcp`; jangan taruh kunci itu di pengaturan klien.
2. Di klien yang mendukung Streamable HTTP dan kredensial Bearer, isi endpoint `http://127.0.0.1:8931/mcp` dan kirim token agen di header `Authorization`.
3. Minta klien memanggil `read_file` dengan `{"path":"hello.txt"}`. Di terminal, jalankan `anywheremcp approvals`, lalu `anywheremcp approve <request-id>`.
4. Minta agen yang sama memanggil `approval_resume` dengan ID permintaan yang dikembalikan. Hasilnya berisi teks file dan revisi SHA-256.
5. Jalankan `anywheremcp revoke <agent-id>` dan hentikan gateway dengan Ctrl+C.

Konsol desktop langsung masuk dari `admin.key` setelah dibuild; lihat [desktop/README.md](desktop/README.md). Gateway tidak menyajikan konsol browser di v2.0.0.

Untuk klien stdio lokal, jalankan binary yang sama dengan argumen `stdio`, `AMCP_HOME` yang sama, dan token agen di `AMCP_TOKEN`. Daemon harus sudah berjalan. `--no-dashboard` tetap diterima sebagai alias no-op untuk skrip lama.

## Cara pakai

### Konsol desktop

Konsol pemilik adalah aplikasi desktop Tauri di `desktop/`. Konsol ini mencakup Connections, Approvals, Policies, Memory, Chat, Workflows, Models, Activity, dan Settings. **Pause access** memblokir panggilan baru dan menghapus persetujuan. **kill switch** mencabut semua token, membatalkan job terkelola, menghentikan desktop virtual, dan menonaktifkan jadwal, kanal, serta konektor native. Kuncinya bertahan setelah restart. Langkah pemulihan ada di [Akses dan persetujuan](docs/access.md#emergency-stop). Catatan build dan menjalankan aplikasi desktop ada di [desktop/README.md](desktop/README.md).

<p align="center"><img src="docs/approvals.png" alt="Tangkapan konsol Night Watch sebelumnya yang menunjukkan antrean persetujuan dengan diff tulis yang menunggu dan permintaan job terdaftar" width="100%"></p>

*Tangkapan konsol Night Watch sebelumnya; tema Daylight saat ini memakai antrean
persetujuan yang sama. Lihat tangkapan Overview di atas.*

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
| Pemilik | `http://127.0.0.1:8932/api` atau CLI | Kunci pemilik |

Kedua listener terikat ke loopback secara bawaan. Klien jarak jauh mencapai listener MCP lewat tunnel yang Anda kendalikan; API pemilik tetap lokal. Lihat [Hubungkan klien](docs/access.md) untuk pendaftaran tunnel, rute OAuth, dan cakupan token, serta [Opsi deployment](docs/DEPLOYMENT.md) untuk setup VPS.

### Persetujuan di luar meja

Buka **Approvals** lalu tab **Channels** di konsol desktop, atau pakai CLI, untuk menghubungkan [Telegram atau WhatsApp Business](docs/approvals.md). Kanal mulai dalam keadaan nonaktif. Webhook bertanda tangan dan ntfy juga tersedia. Keputusan pertama menang di konsol desktop, CLI, dan kanal; penulisan dan job tetap ditinjau secara lokal.

### Lainnya

| Tugas | Mulai di sini |
| --- | --- |
| Hubungkan aplikasi AI web hosted | Buka **Koneksi** lalu klik **Aktifkan akses AI web** untuk Quick Tunnel otomatis satu klik, atau ikuti [Hubungkan aplikasi AI web](docs/connect-ai-web.id.md). |
| Tinjau perubahan | Pilih **Compare versions** pada permintaan tulis. Aktifkan pemulihan file di **Activity** sebelum perubahan jika Anda butuh rollback. |
| Serahkan pekerjaan ke agen lain | Simpan handoff di **Memory**. Biarkan klien berikutnya memanggil `handoff_read`. |
| Cari catatan berdasarkan makna | [Pilih model embedding](docs/models.md) lalu pakai pencarian semantik atau hibrida. |
| Chat dengan model lokal | Pilih model chat dan aktifkan memori atau saran tool per percakapan. |
| Jalankan build berulang | [Daftarkan job](docs/workflows.md), atur urutannya, lalu pilih run manual atau interval. |
| Baca tampilan laporan | [Aktifkan konektor](docs/integrations.md) untuk tampilan SQLite atau repositori. |
| Kendalikan aplikasi uji | Jalankan [desktop virtual](docs/desktop.md) dan ambil kendali saat perlu. |
| Perluas gateway | Pakai [Rust SDK](sdk/README.md) atau adapter tetap. |

## FAQ

### Apakah konsol harus tetap terbuka untuk menyetujui dari HP?

Tidak. Isi kredensial kanal langsung di konsol desktop pada **Approvals → Channels**, restart gateway sekali, aktifkan kanalnya, lalu pakai **Send test notification**. Telegram, WhatsApp Business Platform, webhook bertanda tangan, atau ntfy bisa mengirim permintaan Ask walaupun konsol desktop tertutup. Proses gateway harus tetap berjalan. Setujui atau tolak dari notifikasi untuk permintaan baca yang memenuhi syarat; tulis, edit memori, job, dan argumen tersembunyi tetap butuh tinjauan lokal. Keputusan pertama menang di semua kanal. Kanal bersifat opsional, mulai nonaktif, dan masih eksperimental; lihat [Kanal persetujuan](docs/approvals.md) untuk setup HP dua menit dan batas tiap provider.

### Apakah perlu Tailscale atau Cloudflare untuk akses jarak jauh?

Tidak. Pemakaian loopback tidak butuh keduanya. Untuk klien jarak jauh, Anda bisa memakai proxy HTTPS sendiri, Tailscale Serve, atau Cloudflare Tunnel sekarang, atau reverse tunnel bawaan di VPS Anda ([panduan tunnel](docs/tunnel.md)). Proyek ini tidak mengoperasikan relay publik dan owner API tidak pernah di-tunnel.

### Apakah perlu model lokal atau GPU?

Tidak untuk pemakaian tool dan persetujuan biasa. Pencarian memori mode kata kunci berjalan tanpa model. Pencarian semantik atau hibrida butuh model embedding, dan chat butuh model chat terpisah; keduanya bisa lokal lewat Ollama atau endpoint kompatibel. Mesin kecil cukup untuk model embedding dan chat kecil, dan Anda bisa melewati model sama sekali. Lihat [Model dan memori](docs/models.md#model-choices-and-hardware) untuk pilihan model, kebutuhan RAM dan rekomendasi spek perangkat.

### Apakah aman mengarahkan agen ke checkout utama saya?

Mulai di VM sekali pakai atau user OS terpisah dengan workspace sekali pakai. Jalankan `anywheremcp doctor`, biarkan owner API di loopback, publikasikan hanya `/mcp`, dan pakai token berumur pendek dengan cakupan sempit. Buktikan pencabutan dulu: terbitkan token read-only, panggil tool, jalankan `anywheremcp revoke <id>`, lalu pastikan panggilan berikutnya gagal. Biarkan aturan tulis, job, serta desktop di Ask atau Deny sampai drill lulus. [Batas keamanan](SECURITY.md) dan [drill pencabutan](docs/access.md#preflight-and-revocation-drill) mencantumkan apa yang dilindungi gateway dan apa yang tetap tanggung jawab Anda.

### Apakah agen bisa menyetujui permintaannya sendiri?

Tidak. Hanya kunci pemilik atau kanal persetujuan yang aktif yang bisa memutuskan. Agen hanya bisa memanggil `approval_resume` setelah pemilik menyetujui, dan permintaan dipakai sekali. Mengubah kebijakan atau mencabut token akan meng-expire permintaan yang masih terbuka.

### Di mana file dan kunci saya disimpan?

Workspace tetap di checkout Anda. Konfigurasi, kunci pemilik, catatan SQLite, ledger, dan kredensial tunnel disimpan di direktori state privat (`~/.anywheremcp` secara bawaan) di luar workspace. Jangan menyalin `admin.key` atau token agen ke klien, catatan, atau prompt. Provider model jarak jauh opsional hanya menerima data yang Anda kirim; lihat [Keamanan](SECURITY.md).

### Platform apa saja yang didukung sekarang?

Rilis `v1.0.2` menyediakan gateway untuk Linux x86-64 dan ARM64, macOS Apple Silicon dan Intel, serta Windows x86-64, plus wrapper npm. Branch v2.0.0 menyertakan sumber konsol desktop Tauri dan mengikuti matriks CI 5 target; installer desktop bertanda tangan masih menjadi gerbang rilis. Lihat [Opsi deployment](docs/DEPLOYMENT.md) dan [Kompatibilitas](docs/COMPATIBILITY.md).

### Di mana saya bisa melihat hasil tes nyata?

Tabel [Diuji secara terbuka](#diuji-secara-terbuka) menautkan uji Windows 25 pemeriksaan mentah, tes integrasi reverse tunnel, suite evaluasi dengan JSON yang terikat commit, dan daftar periksa keamanan. Ulangi pemeriksaan lokal dengan perintah di [CONTRIBUTING.md](CONTRIBUTING.md).

## Batas dan deployment

Build ini melayani satu pemilik dan satu checkout tepercaya. Gateway menerima permintaan POST Streamable HTTP di loopback dan mendukung proxy HTTPS terpisah yang dikelola operator atau reverse tunnel bawaan di VPS Anda sendiri. Biarkan owner API di loopback; aplikasi desktop memanggilnya di sana. Proyek ini tidak mengoperasikan relay publik. Lihat [Reverse tunnel bawaan](docs/tunnel.md) dan [Opsi deployment](docs/DEPLOYMENT.md).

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
| [Panduan mulai](docs/getting-started.id.md) ([EN](docs/getting-started.md))<br>[Kartu cepat](docs/quick-card.id.md) ([EN](docs/quick-card.md))<br>[Demo offline](docs/index.html) (buka dari salinan yang sudah diekstrak)<br>[Instalasi Linux](docs/linux.md)<br>[Hubungkan klien](docs/access.md)<br>[Hubungkan aplikasi AI web](docs/connect-ai-web.id.md)<br>[Tunnel bawaan](docs/tunnel.md)<br>[Kanal persetujuan](docs/approvals.md) | [Aplikasi desktop](desktop/README.md)<br>[Arsitektur](docs/ARCHITECTURE.md)<br>[Model dan memori](docs/models.md)<br>[Job dan alur kerja](docs/workflows.md)<br>[Konektor dan integrasi](docs/integrations.md)<br>[Desktop virtual](docs/desktop.md) | [Evaluasi](docs/EVALUATION.md)<br>[Reliability](docs/RELIABILITY.md)<br>[Metodologi performa](docs/PERFORMANCE.md)<br>[Keamanan](SECURITY.md)<br>[Audit](docs/AUDIT.md) dan [analisis pesaing](docs/COMPETITOR-ANALYSIS.md)<br>[Audit kegunaan](docs/USABILITY-AUDIT.md) |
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
