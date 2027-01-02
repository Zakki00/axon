# Excel

Variabel `$app` sudah tersedia. Pakai Write-Output untuk melaporkan hasil, lalu baca hasilnya sebelum "selesai". Jangan panggil $app.Quit() kecuali diminta. Jangan menimpa berkas lama: pakai nama baru atau periksa dengan Test-Path. Anggota lain dari model objek COM aplikasi ini juga boleh dipakai.
Rumus di .Formula memakai nama fungsi bahasa Inggris.

## Workbook baru, data, rumus
```powershell
$wb = $app.Workbooks.Add()
$s = $wb.ActiveSheet
$s.Range("A1").Value2 = "Barang"; $s.Range("B1").Value2 = "Harga"
$s.Range("A2").Value2 = "Buku"; $s.Range("B2").Value2 = 5000
$s.Range("B3").Formula = "=SUM(B2:B2)"
$s.Columns.AutoFit() | Out-Null
Write-Output $wb.Name
```

## Baca lembar aktif
```powershell
$d = $app.ActiveSheet.UsedRange
foreach ($baris in $d.Rows) { Write-Output (($baris.Cells | ForEach-Object { $_.Text }) -join " | ") }
```

## Grafik
```powershell
$s = $app.ActiveSheet
$c = $s.ChartObjects().Add(250, 20, 400, 250)
$c.Chart.SetSourceData($s.UsedRange)
$c.Chart.ChartType = 51
```

## Simpan
```powershell
$jalur = Join-Path ([Environment]::GetFolderPath("MyDocuments")) ("Data {0:yyyyMMdd-HHmmss}.xlsx" -f (Get-Date))
$app.ActiveWorkbook.SaveAs($jalur, 51)
Write-Output $jalur
```
