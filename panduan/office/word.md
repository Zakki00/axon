# Word

Variabel `$app` sudah tersedia. Pakai Write-Output untuk melaporkan hasil, lalu baca hasilnya sebelum "selesai". Jangan panggil $app.Quit() kecuali diminta. Jangan menimpa berkas lama: pakai nama baru atau periksa dengan Test-Path. Anggota lain dari model objek COM aplikasi ini juga boleh dipakai.


## Dokumen baru dan judul
```powershell
$doc = $app.Documents.Add()
$r = $doc.Content
$r.Text = "Judul`rIsi paragraf."
$doc.Paragraphs.Item(1).Style = -2
Write-Output $doc.Name
```

## Baca dokumen aktif
```powershell
Write-Output $app.ActiveDocument.Content.Text
```

## Format, ganti teks, tabel
```powershell
$doc = $app.ActiveDocument
$doc.Content.Font.Name = "Times New Roman"
$doc.Content.Find.Execute("lama",$false,$false,$false,$false,$false,$true,1,$false,"baru",2) | Out-Null
$akhir = $doc.Content; $akhir.InsertParagraphAfter(); $akhir.Collapse(0)
$t = $doc.Tables.Add($akhir, 3, 2); $t.Borders.Enable = 1
$t.Cell(1,1).Range.Text = "Nama"
```

## Simpan dan ekspor PDF
```powershell
$folder = [Environment]::GetFolderPath("MyDocuments")
$jalur = Join-Path $folder ("Dokumen {0:yyyyMMdd-HHmmss}" -f (Get-Date))
$app.ActiveDocument.SaveAs2("$jalur.docx", 16)
$app.ActiveDocument.ExportAsFixedFormat("$jalur.pdf", 17)
Write-Output $jalur
```
