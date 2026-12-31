# Kartu cepat AnywhereMCP

Cetak halaman ini atau simpan di dekat komputer. Satu halaman, empat nilai, enam langkah.

## Empat nilai penting

| Nilai | Di mana mencarinya | Contoh |
| --- | --- | --- |
| Alamat konsol | Aplikasi desktop membuka konsolnya sendiri; pada `v1.0.2` buka alamat lokal ini di browser | `http://127.0.0.1:8932/` |
| Kunci pemilik | Jalankan `anywheremcp admin-key` di host, atau buka `admin.key` di `~/.anywheremcp` | 64 karakter hex |
| Alamat MCP | **Koneksi** setelah gateway berjalan | `http://127.0.0.1:8931/mcp` |
| Token koneksi | Ditampilkan sekali saat Anda memilih **Buat token** | 64 karakter hex |

Jangan taruh kunci pemilik atau token koneksi di pesan chat, catatan, screenshot
atau issue publik.

## Enam langkah

1. Jalankan gateway atau buka aplikasi desktop.
2. Masuk dengan kunci pemilik jika konsol memintanya.
3. Buka **Koneksi** lalu pilih **Tambah koneksi**. Untuk percobaan pertama pakai
   **Hanya baca** dan **Masa berlaku terbatas** 60 menit.
4. Pilih **Buat token**. Salin **Alamat MCP** dan **token koneksi**. Opsional:
   pilih **Uji koneksi**.
5. Di pengaturan MCP atau konektor kustom klien AI, tempel Alamat MCP dan kirim
   token koneksi sebagai Bearer token di header `Authorization`.
6. Saat permintaan muncul di **Persetujuan** atau **Ringkasan**, tinjau buktinya
   lalu pilih **Setujui sekali** atau **Tolak**.

## Keamanan dalam empat baris

- Satu koneksi untuk satu klien AI, supaya bisa dicabut tanpa mengganggu yang lain.
- Periksa path dan pratinjau sebelum menyetujui penulisan.
- Biarkan owner API tetap lokal; hanya rute MCP yang lewat tunnel HTTPS yang Anda kendalikan.
- Pakai tombol merah **Hentikan paksa** jika ada yang mencurigakan. Tombol ini mencabut semua token dan menjeda akses.

## Jika ada yang tidak berjalan

| Masalah | Yang perlu dicek |
| --- | --- |
| Klien tidak bisa terhubung | Gateway masih berjalan? Alamat berakhiran `/mcp`? |
| Permintaan ditolak | Anda memakai token koneksi, bukan kunci pemilik? Token kedaluwarsa atau dicabut? |
| Tidak ada yang muncul di Persetujuan | Cek aturan tool di **Kebijakan**. Mungkin Allow atau Deny. |
| Permintaan kedaluwarsa | Buat permintaan baru atau naikkan batas persetujuan di **Kebijakan**. |
| Pencarian semantik tidak ada | Hubungkan model embedding di **Model**, atau pakai pencarian Kata kunci. |

English: [Quick card](quick-card.md). Detail lainnya:
[Panduan mulai](getting-started.id.md), [Model dan memori](models.md),
[Kanal persetujuan](approvals.md).
