# Access

Variabel `$app` sudah tersedia. Pakai Write-Output untuk melaporkan hasil, lalu baca hasilnya sebelum "selesai". Jangan panggil $app.Quit() kecuali diminta. Jangan menimpa berkas lama: pakai nama baru atau periksa dengan Test-Path. Anggota lain dari model objek COM aplikasi ini juga boleh dipakai.


## Database baru dan tabel
```powershell
$jalur = Join-Path ([Environment]::GetFolderPath("MyDocuments")) ("Data {0:yyyyMMdd-HHmmss}.accdb" -f (Get-Date))
$app.NewCurrentDatabase($jalur)
$app.CurrentDb().Execute("CREATE TABLE Mahasiswa (NIM TEXT(20) PRIMARY KEY, Nama TEXT(100))")
Write-Output $jalur
```

## Isi dan baca
```powershell
$db = $app.CurrentDb()
$db.Execute("INSERT INTO Mahasiswa VALUES ('1','Budi')")
$rs = $db.OpenRecordset("SELECT * FROM Mahasiswa")
while (-not $rs.EOF) { Write-Output $rs.Fields.Item("Nama").Value; $rs.MoveNext() }
$rs.Close()
```
