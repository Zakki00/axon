# Outlook (klasik)

Variabel `$app` sudah tersedia. Pakai Write-Output untuk melaporkan hasil, lalu baca hasilnya sebelum "selesai". Jangan panggil $app.Quit() kecuali diminta. Jangan menimpa berkas lama: pakai nama baru atau periksa dengan Test-Path. Anggota lain dari model objek COM aplikasi ini juga boleh dipakai.
Buat draf dengan Display(). Panggil Send() hanya kalau pengguna meminta mengirim. Outlook baru (new Outlook) tidak mendukung COM.

## Baca 10 email terbaru
```powershell
$kotak = $app.GetNamespace("MAPI").GetDefaultFolder(6).Items
$kotak.Sort("[ReceivedTime]", $true)
$n = [Math]::Min(10, $kotak.Count)
for ($i = 1; $i -le $n; $i++) { $m = $kotak.Item($i); Write-Output "$($m.SenderName): $($m.Subject)" }
```

## Buat draf
```powershell
$m = $app.CreateItem(0)
$m.To = "nama@contoh.com"; $m.Subject = "Judul"; $m.Body = "Isi"
$m.Display()
```

## Jadwal
```powershell
$a = $app.CreateItem(1)
$a.Subject = "Rapat"; $a.Start = (Get-Date).AddDays(1); $a.Duration = 60
$a.Save()
```
