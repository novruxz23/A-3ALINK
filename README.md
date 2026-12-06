# DeX (A<3A)

Ekranın yuxarısında yaşayan qeyd və fayl rəfi. Sayt, müəllim, şagird və süni intellekt yoxdur — hər şey yalnız bu kompüterdə qalır.

- **Qeydlər**: mətn yaz, kopyala (Ctrl+C) və ya bir sözü seç — qeydə düşür.
- **Fayllar**: faylı adaya at, yapışdır və ya Explorer-də kopyala — `%LOCALAPPDATA%\DeX\shelf` qovluğuna kopyalanır; lazım olanda oradan kopyalayıb, açıb və ya çevirib istifadə edirsən.
- **Parametrlər**: adı (standart `A<3A`), kopyalama açarları, səs və s. Heç nə heç bir yerə göndərilmir.

## Build (GitHub Actions)
Actions → "Windows build" → Run workflow → bitəndə "DeX-Windows" artefaktını yüklə (quraşdırıcı `.exe`).
Lokal: `cd windows && npm ci && npm run pack`.
