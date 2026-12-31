# Hubungkan aplikasi AI web

Panduan ini untuk Anda yang ingin asisten AI hosted di web memakai workspace di
komputer pribadi tanpa agen IDE atau terminal di sisi AI. Gateway dan workspace
tetap di komputer pribadi. Pintu HTTPS publik tetap diperlukan karena komputer
rumah di belakang NAT tidak bisa menerima koneksi masuk secara langsung.

Pakai panel **Hubungkan AI web** di bagian atas halaman **Koneksi** pada konsol
desktop. Panel ini memandu tiga langkah dan bisa menguji endpoint publik
sebelum Anda menempelkannya ke aplikasi AI web.

## Yang dibuat wizard

1. **Akses aman**: koneksi read-only bernama `AI web` selama 60 menit. Koneksi
   ini hanya bisa memanggil `list_files` dan `read_file`. Tool tulis, job,
   desktop virtual, dan kontrol pemilik tetap diblokir. Cabut dari panel yang
   sama atau di **Koneksi -> Koneksi aktif**.
2. **Pintu HTTPS publik**: relay sendiri, Cloudflare Quick Tunnel sementara,
   atau URL HTTPS yang sudah Anda jalankan.
3. **Tes endpoint publik**: memeriksa bahwa rute `/mcp` publik menolak request
   tanpa token, menerima token koneksi untuk `tools/list`, tidak membuka
   `/api/state`, dan melayani metadata OAuth bila dipilih.

Owner API tetap di loopback. Jangan pernah mempublikasikan port 8932 atau
`/api/*`.

## Opsi 1: relay sendiri (VPS atau komputer IP publik)

Ini jalur self-hosted tanpa ketergantungan Tailscale atau Cloudflare. Jalankan
relay di VPS atau komputer yang punya IP publik, nama DNS, dan port 443
terbuka. Komputer pribadi menjalankan gateway dan terhubung keluar ke relay.

1. Arahkan nama DNS seperti `mcp.example.org` ke server relay dan buka TCP 80
   serta 443.
2. Di **Koneksi -> Hubungkan AI web**, pilih **Relay sendiri**, isi hostname
   dan email untuk sertifikat TLS, lalu salin perintah yang tampil ke server
   relay:

   ```sh
   curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-relay.sh | sudo sh -s -- --host mcp.example.org --email you@example.org
   ```

   Installer memasang atau mengunduh binary `anywheremcp`, meminta sertifikat
   Let's Encrypt dengan Certbot, membuka port ufw bila ufw aktif, menulis unit
   systemd yang diperketat, menjalankan relay, lalu mencetak satu undangan
   pairing. Diperlukan binary dengan `tunnel serve` (v2.1.0 atau lebih baru,
   atau build `main`). Pakai `--binary /path/to/anywheremcp` untuk memasang
   build lokal di mesin yang sudah punya binary. Undangan disimpan di memori
   `/run/anywheremcp-tunnel/relay.log` hanya sampai installer membacanya, lalu
   log dikosongkan.
3. Tempel undangan sekali pakai `anywheremcp://tunnel?...` ke wizard lalu pilih
   **Hubungkan komputer ini**. Gateway menyimpan kredensial di `tunnel.toml`
   privat dan tersambung ulang otomatis setelah restart.
4. Wizard menampilkan endpoint publik, misalnya
   `https://mcp.example.org/mcp`. Salin URL dan header `Authorization` ke
   aplikasi AI web, lalu pilih **Tes endpoint publik**.

Padanan CLI ada di [Built-in reverse tunnel](tunnel.md). Installer relay tidak
berjalan di sistem tanpa systemd; pakai `anywheremcp tunnel serve` di bawah
service manager Anda sendiri di sana. Perpanjangan sertifikat me-restart relay
lewat deploy hook Certbot yang dipasang installer. Hapus service dengan
`sudo sh install-relay.sh --remove`.

## Opsi 2: Cloudflare Quick Tunnel (sementara)

Pilih **Cloudflare Quick Tunnel** di wizard bila ingin uji singkat tanpa VPS.
Jalur ini mengirim trafik lewat Cloudflare dan URL berubah saat perintah
dijalankan ulang.

1. Pasang `cloudflared` dari Cloudflare di komputer yang menjalankan gateway.
2. Jalankan perintah yang ditampilkan wizard:

   ```sh
   cloudflared tunnel --url http://127.0.0.1:8931
   ```

3. Salin alamat `https://....trycloudflare.com` yang dicetak, tambahkan `/mcp`,
   tempel ke kolom **URL MCP publik**, lalu pilih **Simpan URL publik**.
4. Lanjutkan dengan pengaturan AI web yang sama dan **Tes endpoint publik**.

Cloudflare Quick Tunnel sengaja dilabeli sementara. Untuk hostname permanen,
pakai named Cloudflare Tunnel dengan domain sendiri, atau Opsi 1. Jika
Cloudflare Access aktif, pastikan klien AI web bisa mengirim header Access atau
service token yang diminta; kalau tidak, Access akan memblokir walau token
AnywhereMCP valid.

## Opsi 3: URL HTTPS yang sudah ada

Pilih **URL HTTPS yang sudah ada** bila Anda sudah punya reverse proxy,
Tailscale Serve, atau named Cloudflare Tunnel. Teruskan `POST /mcp` ke
`http://127.0.0.1:8931`, pertahankan header `Host` dan `Authorization` asli,
dan jangan pernah meneruskan port pemilik. Tambahkan dua path metadata OAuth
bila klien AI web memakai OAuth. Lalu daftarkan URL di wizard dan jalankan tes
endpoint publik. Perintah setup Tailscale Serve dan named Cloudflare Tunnel ada
di [Hubungkan klien](access.md).

Tailscale Serve bersifat privat untuk perangkat di tailnet Anda. Server AI web
hosted di luar tailnet tidak bisa menjangkau alamat Serve saja. Pakai Opsi 1,
Opsi 2, atau named Cloudflare Tunnel untuk layanan AI web hosted.

## Tambahkan endpoint ke aplikasi AI web

Di asisten hosted, cari menu **MCP**, **Custom connector**, **Remote MCP
server**, atau **Streamable HTTP**, lalu isi:

```text
Transport: Streamable HTTP
URL: https://mcp.example.org/mcp
Header: Authorization: Bearer <connection token>
```

Pakai token koneksi dari wizard, jangan kunci pemilik. Token hanya tampil di
sesi itu; buat koneksi baru bila Anda menutup panel sebelum menyalinnya. Untuk
pemakaian terus-menerus, buat lease lebih panjang di **Koneksi -> Tambah
koneksi** setelah percobaan berhasil.

Banyak layanan AI web hosted memakai OAuth, bukan header Authorization statis.
AnywhereMCP bisa menjadi OAuth resource server untuk satu hostname. Centang
**Aplikasi AI web ini memakai OAuth** di wizard, isi URL issuer, URL
introspection, client ID, client secret, user introspection dan subject yang
diizinkan, lalu pilih **Simpan pengaturan OAuth**. Wizard memakai token akses
aman sebagai agen lokal yang dipetakan, menulis delapan entri `AMCP_OAUTH_*`
ke `service.env` privat lewat operasi aditif `oauth_config`, dan langsung
menerapkan resource server tanpa restart. Teruskan dua path
`/.well-known/oauth-protected-resource/mcp` serta
`/.well-known/oauth-protected-resource` ke listener MCP; relay bawaan sudah
meneruskannya. Lalu jalankan **Tes endpoint publik** untuk memeriksa metadata.
Konfigurasi manual `AMCP_OAUTH_*` tetap didokumentasikan di
[Hubungkan klien](access.md).

## Pemecahan masalah

| Gejala | Yang dicek |
| --- | --- |
| URL publik tidak tersambung | DNS harus mengarah ke relay, TCP 443 terbuka, dan service relay aktif (`systemctl status anywheremcp-tunnel`) |
| Tes publik tidak bisa menjangkau endpoint | Pastikan relay atau tunnel berjalan dan URL berakhiran `/mcp` |
| Tes bilang endpoint menerima request tanpa token | Proxy atau service bukan listener MCP AnywhereMCP; cek ke mana port 443 atau tunnel diarahkan |
| Tes bilang `/api/state` bukan 404 | Rute publik mungkin mengarah ke port pemilik 8932, bukan port MCP 8931; hentikan rute dan perbaiki dulu |
| Cek token gagal | Pakai token koneksi dari wizard, bukan kunci pemilik; buat akses baru bila kedaluwarsa atau dicabut |
| Aplikasi AI web tidak bisa mengirim header Authorization | Pakai setup OAuth, atau pilih klien AI yang mendukung header custom |
| Cek metadata OAuth gagal | Teruskan `/.well-known/oauth-protected-resource/mcp` dan `/.well-known/oauth-protected-resource` ke listener MCP |
| Tunnel putus setelah gateway restart | Matikan emergency lock, lalu pilih **Sambung ulang** atau jalankan `anywheremcp tunnel connect` |

Pilih **Putuskan akses** di wizard setelah selesai. Tombol itu menghentikan
tunnel bawaan, menghapus URL publik yang tersimpan, dan mencabut token AI web.
**Kill switch** merah juga memutus tunnel bawaan dan mencabut semua token.
