# Panduan mulai untuk yang belum terbiasa dengan terminal

Panduan ini untuk pemilik komputer dan folder kerja. Anda tidak perlu membaca
kode sumber untuk memakai AnywhereMCP. Anda cukup menyalin beberapa perintah,
membuka konsol lokal, membuat satu koneksi, lalu menempelkan dua nilai ke
aplikasi AI Anda.

English: [Getting started](getting-started.md).

## Bagian-bagian utamanya

- **Gateway**: program kecil di komputer Anda yang bisa membaca atau mengubah
  folder kerja yang Anda pilih. Gateway hanya menerima koneksi dari komputer
  ini.
- **Konsol**: jendela untuk menyetujui permintaan, mengatur koneksi dan mengubah
  pengaturan. Di rilis `v1.0.2` yang sudah dipublikasikan, konsol terbuka di
  browser pada `http://127.0.0.1:8932/`. Aplikasi desktop di branch `main`
  membuka konsol yang sama langsung dalam keadaan sudah masuk.
- **Klien AI**: asisten yang sudah Anda pakai, misalnya coding assistant atau
  aplikasi chat yang mendukung MCP server kustom. Setiap klien mendapat token
  koneksi sendiri.
- **Kunci pemilik (owner key)**: kata sandi untuk konsol. Ini bukan token yang
  Anda berikan ke klien AI.

Folder kerja adalah folder biasa. Mulailah dengan folder baru yang tidak berisi
data penting.

## Yang Anda butuhkan

1. Komputer dengan Windows 10 atau lebih baru, macOS, atau Linux. Linux x86-64
   dengan glibc 2.39 atau lebih baru punya installer paling sederhana. Windows
   dan macOS memakai installer npm atau binary rilis.
2. Node.js 18 atau lebih baru jika memasang lewat npm. Node.js hanya diperlukan
   untuk installer. Gateway-nya sendiri adalah program native.
3. Klien AI yang bisa menambahkan MCP server kustom lewat Streamable HTTP dengan
   token Bearer. Nama menu tiap aplikasi berbeda, jadi cari label seperti
   **MCP**, **Custom connector**, **Remote server**, **Streamable HTTP** atau
   **Headers**.
4. Opsional: Ollama atau server model lain jika Anda ingin pencarian memori
   semantik atau chat lokal. Tanpa model pun persetujuan dan pencarian kata
   kunci tetap berjalan.

Rilis `v1.0.2` menyertakan konsol browser lokal. Aplikasi desktop di `main`
masih berupa source preview yang belum ditandatangani; installer desktop resmi
belum dipublikasikan. Jika Anda tidak memakai terminal, gunakan konsol browser
dari rilis resmi atau minta bantuan seseorang untuk menjalankan instalasi sekali
saja.

## Langkah 1: Pasang sekali

Buka terminal: **PowerShell** di Windows, atau **Terminal** di macOS dan Linux.

Jika Node.js sudah terpasang, jalankan:

```sh
npm i -g anywheremcp
```

Linux x86-64 juga punya installer satu baris:

```sh
curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-web.sh | sh
```

Kedua installer mengunduh binary rilis resmi dan memeriksa checksum SHA-256.
Jika unduhan gagal atau checksum tidak cocok, berhenti dan coba lagi dari
[halaman rilis](https://github.com/farrashaykar/AnywhereMCP/releases).

Cek hasil instalasi:

```sh
anywheremcp --version
```

Jika perintah tidak ditemukan di Linux atau macOS, tambahkan `~/.local/bin` ke
PATH atau buka ulang terminal.

## Langkah 2: Siapkan folder percobaan dan jalankan

Di terminal, buat folder baru lalu jalankan inisialisasi di dalamnya:

```sh
mkdir anywheremcp-trial
cd anywheremcp-trial
anywheremcp init .
```

Masukkan satu file biasa ke folder itu, misalnya `hello.txt` berisi teks
`Hello from the workspace`. Setelah itu jalankan gateway:

```sh
anywheremcp start
```

Biarkan jendela terminal ini terbuka selama Anda memakai AnywhereMCP. Di
`v1.0.2`, `start` mencetak alamat konsol dan membukanya di browser. Jika browser
tidak terbuka otomatis, buka:

```text
http://127.0.0.1:8932/
```

Untuk pratinjau desktop dari `main`, buka aplikasi desktop. Aplikasi membaca
kunci pemilik dari folder state privat dan langsung masuk tanpa mengetik kunci.
Catatan build dan cara menjalankan ada di [Aplikasi desktop](../desktop/README.md).

## Langkah 3: Masuk ke konsol

Buka terminal kedua, di folder mana pun, lalu jalankan:

```sh
anywheremcp admin-key
```

Salin satu baris yang muncul dan tempel di halaman masuk konsol. Itu **kunci
pemilik**. Kunci ini tetap di komputer Anda. Jangan pernah menempelnya ke klien
AI, catatan, pesan chat, atau screenshot.

Di aplikasi desktop, proses masuk otomatis jika file kunci valid. Jika aplikasi
menampilkan path, file kunci `admin.key` ada di folder state privat, biasanya
`~/.anywheremcp`.

## Langkah 4: Tambah koneksi pertama

Di konsol:

1. Pilih **Connections**, lalu **Add connection**.
2. Beri nama yang mudah Anda ingat, misalnya `Trial assistant`.
3. Biarkan **Access** di **Read only** untuk percobaan pertama.
4. Biarkan **Lifetime** di **Timed lease** dan pakai 60 menit.
5. Pilih **Create token**.
6. Salin dua nilai yang muncul di panel:
   - **MCP address**, biasanya `http://127.0.0.1:8931/mcp`;
   - **connection token**. Token hanya ditampilkan sekali.
7. Opsional: pilih **Test connection** untuk memastikan token valid dan melihat
   apakah tool baca diizinkan. Tombol ini tidak membuat permintaan persetujuan.

Jika panel ditutup sebelum token disalin, token tidak bisa dilihat lagi. Cabut
koneksi itu lalu buat koneksi baru.

## Langkah 5: Hubungkan klien AI

Di pengaturan klien AI Anda, cari tempat untuk menambahkan MCP server kustom
atau remote connector. Isi dengan nilai berikut:

| Pengaturan | Nilai |
| --- | --- |
| Transport atau tipe | Streamable HTTP |
| Alamat server atau URL | MCP address dari konsol, biasanya `http://127.0.0.1:8931/mcp` |
| Header Authorization | `Bearer` diikuti satu spasi dan connection token |

Sebagian klien meminta token di kolom terpisah. Jika begitu, tempel connection
token saja. Sebagian lain meminta Anda menambah header bernama `Authorization`
dengan nilai `Bearer TOKEN_ANDA`.

Jangan menempel kunci pemilik ke klien. Jangan menaruh token di pesan chat. Jika
Anda membagikan screenshot atau log, samarkan token dan kunci pemilik.

Alamat lokal ini hanya bekerja di komputer yang sama. Untuk klien dari jaringan
lain, Anda perlu tunnel HTTPS atau proxy yang Anda kendalikan; lihat
[Hubungkan aplikasi AI web](connect-ai-web.id.md),
[Hubungkan klien](access.md) dan [Reverse tunnel bawaan](tunnel.md).

## Langkah 6: Coba satu permintaan dan setujui

Minta klien AI menampilkan daftar file di folder kerja, atau membaca
`hello.txt`. Klien akan mengirim permintaan tool ke gateway. Buka **Overview**
atau **Approvals** di konsol.

Permintaan yang membutuhkan keputusan Anda akan menunggu dengan ringkasan dan,
untuk perubahan file, disertai pratinjau. Pilih **Approve once** atau **Reject**.
Keputusan pertama yang menang. Jika Anda tidak melakukan apa-apa, permintaan
kedaluwarsa setelah batas waktu persetujuan, yang awalnya lima menit. Agen AI
tidak bisa menyetujui permintaannya sendiri.

Setelah disetujui, klien melanjutkan pekerjaan dan menampilkan hasilnya. Cek
hasilnya di **Overview** atau **Activity**.

## Langkah 7: Selesaikan percobaan

Setelah selesai:

1. Buka **Connections** dan pilih **Revoke** pada koneksi percobaan.
2. Hentikan gateway dengan `Ctrl+C` di jendela terminal tempat gateway berjalan.
3. Tutup tab browser. Di aplikasi desktop, pilih **Quit** dari menu tray.

Folder percobaan tetap ada di komputer. Hapus jika sudah tidak diperlukan.

## Keamanan sehari-hari

- Pakai koneksi terpisah untuk tiap klien AI supaya Anda bisa mencabut satu
  klien tanpa mengganggu yang lain.
- Utamakan **Read only** dan masa berlaku pendek saat mencoba klien baru.
- Periksa path dan pratinjau sebelum menyetujui penulisan file.
- Jaga kunci pemilik dan token koneksi tetap di luar prompt, catatan, screenshot
  dan issue publik.
- Biarkan konsol pemilik tetap lokal. Hanya alamat MCP yang boleh dibuka lewat
  rute HTTPS yang Anda kendalikan.
- Arahkan gateway ke folder kerja penting setelah percobaan berhasil dan Anda
  membaca [Keamanan](../SECURITY.md).

Tombol merah **Kill switch** di header konsol menghentikan semuanya sekaligus.
Tombol ini mencabut semua token, menghapus permintaan terbuka, menghentikan job
terkelola, menjeda akses, serta menonaktifkan jadwal, kanal dan konektor. Kunci
ini bertahan setelah restart. Langkah pemulihan ada di
[Emergency stop](access.md#emergency-stop).

## Tambahan opsional

| Jika Anda ingin | Buka | Baca |
| --- | --- | --- |
| Menyetujui permintaan dari HP | **Approvals**, lalu **Channels** | [Persetujuan HP dalam 2 menit](approvals.md#approve-from-your-phone-in-2-minutes) |
| Mencari catatan berdasarkan makna atau chat lokal | **Models** | [Pilihan model dan kebutuhan perangkat](models.md#model-choices-and-hardware) |
| Menyimpan catatan dan handoff antar sesi | **Memory** | [Model dan memori](models.md) |
| Menjalankan job yang sama sesuai jadwal | **Workflows** | [Job dan workflow](workflows.md) |
| Mengakses gateway dari jaringan lain | **Connections** | [Reverse tunnel bawaan](tunnel.md) atau [Hubungkan klien](access.md#bring-a-tunnel) |
| Memakai klien AI web atau hosted | **Connections** | [Klien jarak jauh dan OAuth](access.md#use-an-oauth-authorization-server) |

Job dan workflow adalah bagian paling teknis. Keduanya memakai perintah tetap
yang disiapkan oleh orang yang memasang gateway di `jobs.toml`. Anda tetap bisa
menjalankan workflow yang sudah ada tanpa mengedit file itu. **Bantuan setup
job** di **Workflows** bisa memeriksa dan menyimpan satu job perintah tetap
baru; restart gateway setelahnya, lalu ubah aturannya di **Kebijakan**.
Pendamping teknis tetap berguna untuk job Docker, konektor bawaan dan adapter
khusus.

## Jika ada yang tidak berjalan

| Yang Anda lihat | Yang perlu dicek |
| --- | --- |
| Klien AI gagal terhubung | Alamat harus memuat `/mcp` dan memakai `http://127.0.0.1:8931/mcp` di komputer yang sama. Terminal gateway masih terbuka? |
| Klien terhubung tetapi semua permintaan ditolak | Pastikan Anda menempel connection token, bukan kunci pemilik, dan koneksi belum dicabut atau kedaluwarsa. |
| Tidak ada permintaan di Approvals | Aturan tool mungkin **Allow** atau **Deny**. Buka **Policies** dan cek aturannya. Klien juga mungkin memakai tool yang tidak perlu persetujuan. |
| Permintaan kedaluwarsa | Buat permintaan baru dari klien, atau naikkan batas waktu persetujuan di **Policies** sebelum permintaan berikutnya. |
| Konsol browser tidak terbuka | Buka `http://127.0.0.1:8932/` manual. Pastikan `anywheremcp start` masih berjalan dan portnya tidak diubah. |
| Pencarian semantik tidak tersedia | Hubungkan model embedding di **Models**, atau ganti pencarian memori ke **Keyword**. Pencarian kata kunci tidak butuh model. |
| Model terlalu lambat atau komputer berat | Pilih model lebih kecil. Panduan di **Models** mencantumkan kebutuhan memori dan saran untuk laptop 8 GB. |
| Tunnel tidak mau terhubung | Cek server URL, public hostname, dan pastikan kode pairing berasal dari `anywheremcp tunnel serve` serta belum pernah dipakai. Lihat [Tunnel](tunnel.md). |
| Kunci pemilik hilang | Di komputer host, jalankan `anywheremcp admin-key` atau buka `admin.key` di folder state privat. Jika kunci pernah bocor, hentikan gateway dan ganti kuncinya sebelum lanjut. |

## Istilah di konsol

| Istilah | Arti sederhana |
| --- | --- |
| Connection | Satu klien AI beserta token yang dipakainya. Mencabut koneksi hanya memengaruhi klien itu. |
| Agent token | Nilai rahasia yang dikirim klien di setiap permintaan. Berbeda dari kunci pemilik. |
| Lease | Waktu sebelum token kedaluwarsa. Timed lease berakhir sendiri. No lease bertahan sampai dicabut. |
| Allow, Ask, Deny | Allow langsung jalan, Ask menunggu keputusan Anda, Deny memblokir panggilan. |
| Handoff | Ringkasan singkat yang ditinggalkan satu asisten untuk sesi berikutnya. |
| Embeddings | Model opsional yang membantu pencarian menemukan makna terkait, bukan hanya kata yang sama persis. |
| Loopback atau local only | Layanan hanya menerima koneksi dari komputer ini, bukan dari internet. |

Tombol **Help & guide** di sidebar konsol menampilkan ulang langkah singkat dan
daftar istilah ini saat aplikasi terbuka.

## Lokasi file

Folder kerja adalah folder yang Anda pilih. Pengaturan, kunci pemilik, catatan,
token dan catatan audit disimpan di folder state privat di luar folder kerja,
biasanya `~/.anywheremcp`. Jangan menyalin `admin.key` atau token ke klien,
catatan atau prompt. Detail lengkap ada di [Keamanan](../SECURITY.md) dan
[Arsitektur](ARCHITECTURE.md).

Untuk detail berikutnya, lihat [Hubungkan klien](access.md),
[Persetujuan dari perangkat lain](approvals.md) dan [Model dan memori](models.md).
Audit kegunaan di balik panduan ini ada di [Audit kegunaan](USABILITY-AUDIT.md).
