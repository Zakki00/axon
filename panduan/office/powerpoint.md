# PowerPoint

Variabel `$app` sudah tersedia. Pakai Write-Output untuk melaporkan hasil, lalu baca hasilnya sebelum "selesai". Jangan panggil $app.Quit() kecuali diminta. Jangan menimpa berkas lama: pakai nama baru atau periksa dengan Test-Path. Anggota lain dari model objek COM aplikasi ini juga boleh dipakai.


## Presentasi baru
```powershell
$p = $app.Presentations.Add()
$s = $p.Slides.Add(1, 1)
$s.Shapes.Item(1).TextFrame.TextRange.Text = "Judul"
$s.Shapes.Item(2).TextFrame.TextRange.Text = "Subjudul"
$s2 = $p.Slides.Add(2, 2)
$s2.Shapes.Item(1).TextFrame.TextRange.Text = "Materi"
$s2.Shapes.Item(2).TextFrame.TextRange.Text = "Poin satu`rPoin dua"
```

## Baca isi slide
```powershell
foreach ($s in $app.ActivePresentation.Slides) {
  foreach ($b in $s.Shapes) { if ($b.HasTextFrame) { Write-Output "$($s.SlideIndex): $($b.TextFrame.TextRange.Text)" } }
}
```

## Gambar, transisi, simpan
```powershell
$p = $app.ActivePresentation
$p.Slides.Item(1).SlideShowTransition.EntryEffect = 3849
$jalur = Join-Path ([Environment]::GetFolderPath("MyDocuments")) ("Presentasi {0:yyyyMMdd-HHmmss}.pptx" -f (Get-Date))
$p.SaveAs($jalur)
Write-Output $jalur
```
