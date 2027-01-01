# Hubungkan aplikasi AI web

Panduan ini untuk Anda yang ingin asisten AI hosted di web memakai workspace di
komputer pribadi tanpa agen IDE atau terminal di sisi AI. Gateway dan workspace
tetap di komputer pribadi. Pintu HTTPS publik tetap diperlukan karena komputer
rumah di belakang NAT tidak bisa menerima koneksi masuk secara langsung.

Buka **Koneksi** di konsol desktop lalu pakai panel **Hubungkan AI web**. Jalur
bawaannya satu klik: panel membuat token read-only permanen dan menjalankan
Quick Tunnel publik sementara secara otomatis. Pilih provider di **Provider
tunnel**: Cloudflare Quick Tunnel (bawaan), localhost.run lewat OpenSSH, Pinggy
lewat OpenSSH, atau **Reverse tunnel bawaan (relay sendiri)** setelah dikonfigurasi
di bawah. Tidak perlu akun dan tidak perlu domain untuk tiga provider Quick
Tunnel.

## Bawaan: Quick Tunnel otomatis

1. Pilih **Provider tunnel** jika tidak ingin memakai Cloudflare.
2. Klik **Aktifkan akses AI web**.
3. Panel membuat token read-only bernama `AI web` dengan akses hanya ke
   `list_files` dan `read_file`. Token tidak punya masa berlaku dan tetap sama
   setelah restart sampai Anda mencabut atau merotasinya.
4. Gateway menjalankan helper provider terpilih dan mempublikasikan
   `127.0.0.1:8931`: Cloudflare mengunduh helper `cloudflared` versi tetap dengan
   verifikasi checksum ke direktori state privat, sedangkan localhost.run dan
   Pinggy memakai klien OpenSSH (`ssh`) di komputer. Pinggy membuat kunci privat
   khusus di direktori state dan menambahkannya ke `quick_known_hosts` privat;
   localhost.run terhubung dengan `nokey@localhost.run`.
5. Panel menampilkan URL publik dengan path unik untuk koneksi itu, misalnya
   `https://random-words.trycloudflare.com/mcp/13`, dan header
   `Authorization: Bearer <token>`. Path lama `/mcp` tetap menerima token yang
   valid, sedangkan `/mcp/{id}` hanya menerima token koneksi itu sendiri. Klien
   OAuth bisa memakai `/mcp` atau path unik `/mcp/{id}` yang sama; reverse
   proxy juga harus meneruskan path metadata
   `/.well-known/oauth-protected-resource/mcp/{id}` yang cocok. Untuk reverse
   tunnel bawaan, perbarui binary relay ke versi ini agar meneruskan `/mcp/{id}`;
   relay lama tetap bekerja dengan `/mcp`. Salin keduanya ke aplikasi AI web dan
   opsional jalankan **Tes endpoint publik**.
6. Pakai **Matikan akses publik** untuk menghentikan tunnel tanpa mencabut token.
   Pakai **Cabut akses** untuk mematikan tunnel, menghapus hostname, menghapus
   OAuth, dan mencabut token `AI web`.

Sifat Quick Tunnel:

- Ketiga provider memakai jaringan pihak ketiga. Tidak butuh akun atau domain
  pengguna, tetapi URL publik bersifat sementara dan berubah saat tunnel
  dinyalakan lagi atau gateway restart. Token tetap sama sampai dicabut.
- **Cloudflare Quick Tunnel** memakai jaringan Cloudflare dan mengunduh helper
  sendiri. **localhost.run** memakai OpenSSH; alamat gratis berganti dan berbagi
  bandwidth. **Pinggy** memakai OpenSSH dengan kunci lokal yang dibuat otomatis;
  tunnel gratis Pinggy kedaluwarsa setelah 60 menit. Panel menonaktifkan provider
  bila OpenSSH (`ssh`, dan `ssh-keygen` untuk Pinggy) tidak ada di komputer.
  Matikan akses publik sebelum mengganti provider.
- Setelah restart, panel menampilkan status token aktif tetapi tidak menampilkan
  ulang token demi keamanan. Jika perlu salinan baru, pilih **Rotasi token**;
  URL publik tidak berubah saat rotasi.
- **Hanya satu koneksi AI aktif bersamaan** mengubah batas konkurensi antara satu
  agen aktif dan satu panggilan (idle 60 detik) dengan bawaan 8 agen dan 8
  panggilan. Token tidak berubah.
- **Tes endpoint publik** memeriksa hostname Quick Tunnel lewat Cloudflare DNS
  over HTTPS, jadi router atau resolver ISP lokal yang memblokir atau lambat
  memperbarui `trycloudflare.com` tidak menutupi tunnel yang sebenarnya bekerja.
  Jika browser di komputer yang sama tetap tidak bisa membuka URL, pakai
  resolver DNS lain di komputer itu; layanan AI web hosted di jaringan lain tetap
  bisa menjangkaunya.
- Owner API tetap di loopback dan tidak pernah ditunnel. Hanya listener MCP yang
  dipublikasikan.

Gateway juga menyimpan field provider di `quick.toml` privat untuk provider
relay AnywhereMCP terkelola di masa depan. Provider Cloudflare adalah provider
otomatis yang tersedia sekarang.

## Opsi lanjutan

Buka **Opsi lanjutan** di panel untuk jalur manual.

### Reverse tunnel bawaan (relay sendiri)

Ini jalur self-hosted: relay bawaan AnywhereMCP, bukan OpenSSH, Tailscale, atau
Cloudflare. Jalankan relay di VPS atau komputer yang punya IP publik, nama DNS,
dan port 443 terbuka. Komputer pribadi menjalankan gateway dan terhubung keluar
ke relay. Komputer pribadi tidak butuh klien OpenSSH.

1. Arahkan nama DNS seperti `mcp.example.org` ke server relay dan buka TCP 80
   serta 443.
2. Salin perintah installer yang tampil di panel ke server relay:

   ```sh
   curl -fsSL https://raw.githubusercontent.com/farrashaykar/AnywhereMCP/main/packaging/install-relay.sh | sudo sh -s -- --host mcp.example.org --email you@example.org
   ```

   Installer memasang atau mengunduh binary `anywheremcp`, meminta sertifikat
   Let's Encrypt dengan Certbot, membuka port ufw bila ufw aktif, menulis unit
   systemd yang diperketat, menjalankan relay, lalu mencetak satu undangan
   pairing. Diperlukan binary dengan `tunnel serve` (v2.1.0 atau lebih baru,
   atau build `main`). Pakai `--binary /path/to/anywheremcp` untuk memasang
   build lokal. Undangan disimpan di memori runtime `/run/anywheremcp-tunnel/`
   hanya sampai installer membacanya, lalu log dikosongkan.
3. Tempel undangan sekali pakai `anywheremcp://tunnel?...` ke kolom lanjutan dan
   pilih **Hubungkan komputer ini**. Gateway menyimpan kredensial di
   `tunnel.toml` privat dan tersambung ulang otomatis setelah restart.
4. Jalankan **Tes endpoint publik** dan pakai token serta header yang sama di
   aplikasi AI web. Pengaturan OAuth di panel lanjutan cocok untuk hostname
   tetap ini.

Padanan CLI ada di [Built-in reverse tunnel](tunnel.md). Installer relay tidak
berjalan di sistem tanpa systemd; pakai `anywheremcp tunnel serve` di bawah
service manager Anda sendiri di sana. Perpanjangan sertifikat me-restart relay
lewat deploy hook Certbot yang dipasang installer. Hapus service dengan
`sudo sh install-relay.sh --remove`.

### URL HTTPS yang sudah ada

Pakai reverse proxy, Tailscale Serve, atau named Cloudflare Tunnel yang sudah
meneruskan `POST /mcp` ke `http://127.0.0.1:8931`. Pertahankan header `Host`
dan `Authorization` asli, jangan pernah meneruskan port pemilik, dan daftarkan
URL di **Koneksi** lewat kontrol tunnel di bawah panel. Tambahkan path metadata
OAuth sesuai endpoint yang dipakai bila klien AI web memakai OAuth. Perintah
setup Tailscale Serve
dan named Cloudflare Tunnel ada di [Hubungkan klien](access.md).

Tailscale Serve bersifat privat untuk perangkat di tailnet Anda. Server AI web
hosted di luar tailnet tidak bisa menjangkau alamat Serve saja. Pakai Quick
Tunnel otomatis, named Cloudflare Tunnel, atau relay sendiri untuk layanan AI
web hosted.

### Pengaturan OAuth

Banyak layanan AI web hosted memakai OAuth, bukan header Authorization statis.
AnywhereMCP bisa menjadi OAuth resource server untuk satu hostname. Di bagian
OAuth lanjutan isi URL issuer, URL introspection, client ID, client secret,
user introspection, dan subject yang diizinkan, lalu pilih **Simpan pengaturan
OAuth**. Wizard memakai token `AI web` aktif sebagai agen lokal yang dipetakan,
menulis delapan entri `AMCP_OAUTH_*` ke `service.env` privat lewat operasi
aditif `oauth_config`, dan langsung menerapkan resource server tanpa restart.

OAuth membutuhkan hostname tetap. URL Cloudflare Quick Tunnel berubah saat
restart, jadi pakai OAuth dengan relay sendiri atau named tunnel, atau simpan
ulang OAuth setelah hostname Quick Tunnel berubah. Teruskan path metadata
sesuai endpoint yang dipakai: `/.well-known/oauth-protected-resource/mcp` serta
`/.well-known/oauth-protected-resource` untuk `/mcp`, atau
`/.well-known/oauth-protected-resource/mcp/{id}` plus path metadata root untuk
`/mcp/{id}`. Lalu jalankan **Tes endpoint publik**. Konfigurasi manual
`AMCP_OAUTH_*` ada di
[Hubungkan klien](access.md).

## Pemecahan masalah

| Gejala | Yang dicek |
| --- | --- |
| Quick Tunnel tidak mau mulai | Cek internet; start pertama mengunduh helper `cloudflared` versi tetap. Lihat error di panel |
| URL publik tidak tersambung | Tunggu beberapa detik setelah URL muncul, pastikan URL berakhiran `/mcp`, lalu ulangi **Tes endpoint publik** |
| Tes tidak bisa menjangkau endpoint | Quick Tunnel mungkin belum siap atau helper gagal; tunggu beberapa detik, ulangi **Tes endpoint publik**, atau matikan lalu nyalakan lagi akses publik. Tes sudah memakai fallback Cloudflare DNS untuk hostname `trycloudflare.com` |
| Tes bilang endpoint menerima request tanpa token | URL publik tidak mengarah ke listener MCP AnywhereMCP; hentikan lalu nyalakan lagi tunnel |
| Tes bilang `/api/state` bukan 404 | Rute publik mengarah ke port pemilik 8932, bukan port MCP 8931; perbaiki segera |
| Aplikasi AI web menolak token setelah restart | Token tetap valid setelah restart; pastikan URL sudah diperbarui ke URL Quick Tunnel yang baru |
| Token hilang setelah restart | Pilih **Rotasi token** untuk membuat salinan baru; URL publik tetap sama |
| Metadata OAuth gagal | OAuth butuh hostname tetap; pakai jalur relay sendiri atau perbarui hostname OAuth setelah Quick Tunnel restart |
| URL publik berubah | Quick Tunnel memang sementara; matikan dan nyalakan lagi, lalu perbarui URL di aplikasi AI web |
| Provider nonaktif di daftar | Pasang OpenSSH agar `ssh` (dan `ssh-keygen` untuk Pinggy) ada di PATH, lalu muat ulang panel |
| Pinggy berhenti setelah satu jam | Tunnel gratis Pinggy kedaluwarsa setelah 60 menit; aktifkan lagi atau pilih provider lain |

Pilih **Cabut akses** setelah selesai. Tombol itu menghentikan tunnel, menghapus
URL publik, menghapus OAuth untuk akses terkelola, menghapus kunci SSH khusus
dan file known-hosts, lalu mencabut token `AI web`. Pasangan relay Reverse
tunnel bawaan tetap disimpan agar Anda bisa menyambung lagi tanpa memasang relay
ulang. **Kill switch** merah juga memutus Quick Tunnel dan mencabut semua token.
