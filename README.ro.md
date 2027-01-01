<p align="center"><img src="assets/icon.png" width="96" alt="Iconița NetHelmet"></p>

# NetHelmet

[English](README.md) | Română

[![Descărcări](https://img.shields.io/github/downloads/RaulCapelaru/NetHelmet/total?style=for-the-badge&label=Desc%C4%83rc%C4%83ri&color=ffc61a)](../../releases/latest) [![Versiune](https://img.shields.io/github/v/release/RaulCapelaru/NetHelmet?style=for-the-badge&label=Versiune&color=ffc61a)](../../releases/latest) [![Stele](https://img.shields.io/github/stars/RaulCapelaru/NetHelmet?style=for-the-badge&label=Stele&color=f59e0b)](../../stargazers) [![Licență](https://img.shields.io/github/license/RaulCapelaru/NetHelmet?style=for-the-badge&label=Licen%C8%9B%C4%83&color=8a887e)](LICENSE) [![Ko-fi](https://img.shields.io/badge/Ko--fi-Sus%C8%9Bine-ff5e5b?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/raulcapelaru)

Interfață gratuită și open-source pentru firewall-ul inclus deja în **Windows 10 / 11**, scrisă în Rust. Vezi ce aplicații folosesc internetul și decizi pentru fiecare. Un singur `.exe` mic, fără driver, fără telemetrie.

<p align="center"><img src="docs/ro/live.png" alt="Pagina Live din NetHelmet: aplicațiile în stânga, țările în dreapta" width="820"></p>

## Funcții
- **Live**: aplicațiile tale, țările cu care comunică și traficul dintre ele
- **Aplicații**: permiți sau blochezi fiecare aplicație, separat pentru conexiunile trimise și primite
- **Reguli**: permiți sau blochezi un port, o adresă IP sau un program, cu reguli gata făcute pentru servere Minecraft, Remote Desktop și partajarea de fișiere
- **Acces temporar**: permiți o aplicație blocată timp de 15 minute, 1 oră sau 4 ore
- **Explicații pe înțeles**: „Comunică cu un server de jocuri din Germania” în loc de o adresă și un port
- **Scor de siguranță**: un număr de la 0 la 100, cu un buton pentru fiecare lucru pe care îl poți remedia
- **Paznic**: îți arată când alt program adaugă o regulă în firewall și te lasă să o anulezi
- **Profiluri**: Acasă, Public, Gaming, Streaming și Blocare totală, care oprește tot traficul
- **Automatizări**: un profil pentru fiecare rețea și ore în care o aplicație nu are net
- **Cronologie**: ce s-a conectat, ce a fost blocat și când
- Iconiță lângă ceas, salvarea și restaurarea regulilor, română și engleză (se schimbă din Settings)

## Capturi de ecran
<table>
<tr><td width="50%"><img src="docs/ro/apps.png" alt="Aplicații"><br><b>Aplicații</b></td><td width="50%"><img src="docs/ro/rules.png" alt="Reguli"><br><b>Reguli</b></td></tr>
<tr><td width="50%"><img src="docs/ro/rule.png" alt="Editorul de reguli"><br><b>Editorul de reguli</b></td><td width="50%"><img src="docs/ro/guard.png" alt="Paznic"><br><b>Paznic</b></td></tr>
<tr><td width="50%"><img src="docs/ro/auto.png" alt="Automatizări"><br><b>Automatizări</b></td><td width="50%"><img src="docs/ro/time.png" alt="Cronologie"><br><b>Cronologie</b></td></tr>
</table>

Capturile folosesc date de exemplu. Ca să explorezi la fel, fără să modifici nimic, rulează `NetHelmet.exe --demo`.

## Descărcare
1. Ia `NetHelmet.exe` din [ultimul release](../../releases/latest).
2. Deschide-l, acceptă cererea de Administrator și apasă **Install**.

Ca să actualizezi, deschide fișierul mai nou și apasă **Update**. Regulile tale se păstrează.

Windows SmartScreen poate avertiza pentru o aplicație nesemnată: apasă **More info**, apoi **Run anyway**. Poți verifica fișierul cu `SHA256SUMS.txt` din release:

```
certutil -hashfile NetHelmet.exe SHA256
```

Ca să îl elimini, deschide **Settings > Apps > Installed apps**. Regulile NetHelmet se șterg, iar setările de firewall pe care le-a schimbat revin la cele dinainte.

## Linie de comandă

| Comandă | Rezultat |
| --- | --- |
| `NetHelmet.exe --demo` | Deschide cu date de exemplu, nu modifică nimic |
| `NetHelmet.exe --install --quiet` | Instalează fără fereastră |
| `NetHelmet.exe --uninstall --quiet` | Dezinstalează fără fereastră |

## Cum funcționează

| Parte | Rol |
| --- | --- |
| Fereastra | Arată totul și trimite alegerile tale către serviciu |
| Serviciul | *NetHelmet Firewall Service* aplică regulile prin interfața oficială Windows Firewall, rulează programul orar și urmărește regulile noi |
| Iconița | Rulează fără drepturi de Administrator și poate doar să citească starea |

Fereastra și serviciul comunică printr-un canal local, deschis doar administratorilor și sistemului Windows, deci un program obișnuit nu se poate debloca singur. NetHelmet nu trimite nimic pe internet. Datele rămân în `C:\Program Files\NetHelmet\data`.

## Bine de știut
- O regulă de blocare câștigă mereu în fața uneia care permite. Așa funcționează Windows Firewall.
- Regulile folosesc adrese IP, nu nume de site-uri.
- Blocarea unei aplicații poate să nu închidă o conexiune deja deschisă.
- Țara poate fi greșită pentru unele adrese, iar conexiunile foarte scurte pot lipsi din cronologie.
- În Gaming și Streaming, un program care are propria regulă de permitere în Windows se poate conecta în continuare, dacă nu e în lista NetHelmet.
- Dacă alt program de securitate înlocuiește Windows Firewall, regulile NetHelmet nu au efect.

## Compilare din sursă
Necesită [Rust](https://rustup.rs) și Visual Studio C++ Build Tools cu Windows SDK.

```
cargo build --release
```

Rezultatul este `target\release\nethelmet.exe`. Testele se rulează cu `cargo test`. Unele modifică pentru o clipă firewall-ul real, deci rulează doar la cerere, într-un terminal de Administrator: `cargo test -- --ignored --test-threads 1`.

## Susține proiectul
NetHelmet este gratuit. Dacă te ajută, îl poți [susține pe Ko-fi](https://ko-fi.com/raulcapelaru).

## Credite
- Datele despre țări: NRO ([nro.net](https://www.nro.net)), CC BY 4.0, pregătite de [ip-location-db](https://github.com/sapics/ip-location-db)
- Numele țărilor: Unicode CLDR
- Font: Barlow, [SIL Open Font License](assets/Barlow-OFL.txt)

## Licență
MIT, vezi [LICENSE](LICENSE). Windows este o marcă Microsoft. NetHelmet nu are legătură cu Microsoft.


Creat împreună cu [Claude](https://claude.ai).
