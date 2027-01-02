# Project

Variabel `$app` sudah tersedia. Pakai Write-Output untuk melaporkan hasil, lalu baca hasilnya sebelum "selesai". Jangan panggil $app.Quit() kecuali diminta. Jangan menimpa berkas lama: pakai nama baru atau periksa dengan Test-Path. Anggota lain dari model objek COM aplikasi ini juga boleh dipakai.
Hanya jalan kalau Microsoft Project terpasang.

## Proyek baru
```powershell
$app.FileNew() | Out-Null
$t = $app.ActiveProject.Tasks.Add("Analisis")
$t.Duration = "3d"
```
