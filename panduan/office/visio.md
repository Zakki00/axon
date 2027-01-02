# Visio

Variabel `$app` sudah tersedia. Pakai Write-Output untuk melaporkan hasil, lalu baca hasilnya sebelum "selesai". Jangan panggil $app.Quit() kecuali diminta. Jangan menimpa berkas lama: pakai nama baru atau periksa dengan Test-Path. Anggota lain dari model objek COM aplikasi ini juga boleh dipakai.
Hanya jalan kalau Visio terpasang.

## Diagram baru
```powershell
$doc = $app.Documents.Add("")
$h = $app.ActivePage
$a = $h.DrawRectangle(1,8,3,9); $a.Text = "Mulai"
$b = $h.DrawRectangle(1,6,3,7); $b.Text = "Selesai"
$a.AutoConnect($b, 2)
```
