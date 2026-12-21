<div align="center">

<img src="assets/trustdpi-256.png" width="96" alt="TRustDPI">

# TRustDPI

*Eski adıyla Geçit · formerly Geçit*

**Built in Rust. Designed for freedom.** Açık kaynak, uyarlanabilir DPI aşımı.<br>
**Discord ve engelli siteler için DPI aşımı. Tek küçük program, Rust ile yazıldı.**<br>
Servis yok, sürücü yok, DLL enjeksiyonu yok, yönetici izni yok.

[İndir](https://github.com/emirhankiziloglu/trustdpi/releases/latest) · [Nasıl çalışır](#nasıl-çalışır) · [SSS](#sss) · [English](#english)

Yapımcı: **[Emirhan Kızıloğlu](https://emirhankiziloglu.com)** · [emirhankiziloglu.com](https://emirhankiziloglu.com)

<img src="docs/screenshot.png" width="820" alt="TRustDPI penceresi: Panel">

</div>

## Neden?

Türkiye'de Discord, servis sağlayıcıların DPI cihazlarıyla engelleniyor: bağlantının ilk TLS
mesajında (ClientHello) `discord.com` adı görülünce bağlantı kesiliyor. SplitWire-Turkey gibi
araçlar bunu ByeDPI, zapret, GoodbyeDPI, WireSock, ProxiFyre, drover (Discord'a DLL), dnscrypt-proxy
ve Windows servisleriyle çözüyor. Hepsi çalışıyor ama ağır: .NET kurulumu, sürücüler, yönetici izni,
servisler ve dakikalar süren taramalar gerekiyor.

TRustDPI aynı işi tek bir exe ile yapıyor:

| | SplitWire-Turkey | TRustDPI |
| --- | --- | --- |
| Kurulum | .NET 8, VC++, sürücüler, servisler | 2,3 MB setup (yönetici izni yok) ya da tek exe |
| Yönetici izni | Gerekli | Gerekmez |
| Doğru yöntemi bulmak | blockcheck: 2–50 dakika | Otomatik test: ~1 saniye |
| Discord'a müdahale | `version.dll` (drover) Discord klasörüne kopyalanır | Hiçbir dosyaya dokunmaz |
| Hangi siteler | ByeDPI tüneliyle tüm siteler | Tüm siteler (varsayılan) ya da yalnızca bir liste; liste tutman gerekmez |
| Kapatınca | Servisleri ayrıca kaldırmak gerekir | Her şey eski haline döner |
| Arayüz | Yöntem başına bir sekme, kurulum düğmeleri | Material UI: canlı panel, Discord erişim durumu, geçen sitelerin listesi, açık/koyu tema |
| Arka planda | Windows servisi | Bildirim alanı simgesi (Başlat/Durdur/Çık) |
| Çalışıp çalışmadığını görmek | Yok | API, gateway ve CDN için tek tek "Erişilebilir · 58 ms" |
| Yavaşlatılan HTTP indirmeleri | Yalnızca WireSock/WARP tüneliyle | HTTP → HTTPS yükseltme: ölçümde 0,3 MB/s → 71 MB/s |
| Proxy'ye uymayan programlar, sesli sohbet | WireSock kurulumu | Uygulamalar'dan tek tıkla Cloudflare WARP |

## Kullanım

1. [Releases](https://github.com/emirhankiziloglu/trustdpi/releases/latest) sayfasından **`Gecit-Setup-<sürüm>.exe`**'yi
   indirip çalıştır. Yönetici izni istemez; TRustDPI'ı senin hesabına kurar, Başlat menüsüne ekler ve
   güncellemede aynı yere yazar. Kaldırınca Windows proxy ayarını ve "Windows açılınca başlat"ı geri alır.
   Kurulum istemiyorsan aynı sayfadaki **`gecit-<sürüm>-portable.exe`** tek başına çalışır.
   (İmzalı değil; SmartScreen uyarırsa **Ek bilgi → Yine de çalıştır**.)
2. TRustDPI kendini test eder, işe yarayan yöntemi seçer ve Windows'un proxy ayarını kendine yönlendirir.
   Varsayılan olarak **her site** TRustDPI'dan geçer (yerel ağ hariç), SplitWire'daki ByeDPI tüneli gibi;
   site eklemen gerekmez. Engelli olmayan siteler eskisi gibi açılır. İstersen **Siteler** sayfasından
   "Yalnızca listedeki siteler"e geçip Discord, Roblox, Wattpad gibi hazır listelerle çalışabilirsin.
3. Tarayıcıda discord.com açılır. Discord uygulaması için **Discord → TRustDPI ile yeniden başlat**.

Pencereyi kapatınca TRustDPI bildirim alanında çalışmaya devam eder; simgeye tıklayınca geri gelir. Simgeye
sağ tıklayıp **Çıkış** seçince Windows proxy ayarı eski haline döner. İstersen **Ayarlar → Windows açılınca
başlat** seçeneğini aç.

Arayüz Türkçe, İngilizce, Rusça ve İspanyolca; dil Windows'un ya da macOS'un dilinden seçilir, **Ayarlar →
Dil**'den değiştirilebilir.

**Güncelleme:** 0.8.0'dan itibaren TRustDPI açılışta ve günde iki kez GitHub'da yeni sürüm var mı diye bakar.
Varsa pencerenin üstünde "TRustDPI X hazır" yazar; **Güncelle**'ye basınca indirir, yayınlanan SHA-256 ile
doğrular, kurar ve birkaç saniye içinde yeniden açılır. Setup, portable exe ve Mac'te çalışır; bir şey
kurmadan önce sorar. Kapatmak için **Ayarlar → Güncellemeler**.

TRustDPI'ın sayfaları:

- **Durum:** tek cümlelik cevap (TRustDPI çalışıyor · Discord erişilebilir) ve bir şey ters gidiyorsa yapılacak
  tek şey (Başlat, çalışan yönteme geç, WARP…). Altında Discord'un üç servisi. TRustDPI hangi sitelere
  gittiğinin listesini tutmaz; yalnızca Discord trafiğinin en son ne zaman geçtiğini bilir.
- **Siteler:** **Bir site açılmıyor mu?** Adresini yaz; TRustDPI onu her yolla dener, doğrudan engelli mi, hangi
  yöntem açıyor söyler ve gerekeni önerir (listeye ekle, yönteme geç, WARP). Tüm siteler modunda
  **TRustDPI'dan geçmesin** listesi (banka, iş VPN'i, sorun çıkaran site); liste modunda hazır listeler ve kendi
  alan adların.
- **Uygulamalar:** Discord'u TRustDPI ile başlatma (ne zaman başlatıldığı ve trafiğinin TRustDPI'dan geçtiği
  görünür), WARP, elle bağlamak için proxy adresleri.
- **Ayarlar:** yöntem (kullanılan, çalışıyor mu, dört yol ve sonuçları **Ayrıntılar**'da), Windows proxy
  ayarı, şifreli DNS, port, başlangıç, tema, dil, güncellemeler, kayıtlar.

> SplitWire-Turkey'in **ByeDPI DLL** kurulumu varsa, Discord klasöründeki `version.dll` Discord'u hâlâ
> ByeDPI'a (127.0.0.1:1080) gönderir. TRustDPI bunu fark edip uyarır. TRustDPI'ı kullanmak için SplitWire'da
> **ByeDPI'ı Kaldır**'a bas.

### macOS

Apple Silicon ve Intel Mac'lerde çalışır (macOS 11 ve sonrası). En kolay yol: **Terminal**'i aç, şunu
yapıştır, Enter'a bas. Son sürümü indirir, Uygulamalar'a koyar ve açar; güncellemek için de aynı komut:

```bash
curl -fsSL https://raw.githubusercontent.com/emirhankiziloglu/trustdpi/main/install-macos.sh | bash
```

Release sayfasındaki **`Gecit-<sürüm>-macOS.dmg`** dosyasını tarayıcıdan indirirsen macOS
**"Apple, Gecit öğesinin… doğrulayamadı"** deyip açmaz, çünkü TRustDPI Apple'ın ücretli onayından
(notarization) geçmedi. O zaman:

- **Sistem Ayarları → Gizlilik ve Güvenlik**'e gir, en alttaki "Gecit engellendi" satırında
  **Yine de Aç**'a bas (macOS 15'te sağ tık → Aç artık işe yaramıyor), ya da
- Terminal'de `xattr -dr com.apple.quarantine /Applications/Gecit.app` çalıştırıp TRustDPI'ı yeniden aç.

Diğer notlar:

- Sistem proxy ayarını değiştirirken macOS bir kez yönetici parolanı sorabilir.
- Mac sürümü yeni; sorun görürsen [bildir](https://github.com/emirhankiziloglu/trustdpi/issues).

### Diğer uygulamalar

TRustDPI `127.0.0.1:10801` adresinde hem **SOCKS5** hem **HTTP** proxy'dir. Proxy ayarı olan her
uygulamada bu adresi kullanabilirsin.

### Komut satırı

```text
gecit --check                 bu bağlantıda hangi yöntemin işe yaradığını test eder
gecit --serve [--port N]      yalnızca proxy'yi çalıştırır (pencere yok)
gecit --restore-proxy         Windows proxy ayarını geri alır (çökme sonrası)
gecit --report                tanılama raporu (ziyaret edilen siteler ve IP adresi olmadan)
gecit --update                yeni sürüm varsa indirir ve kurar
```

```text
> gecit --check
  none                     discord.com: BLOCKED   gateway.discord.gg: BLOCKED   cdn.discordapp.com: BLOCKED
  tlsrec-sni               discord.com: ok 58 ms  gateway.discord.gg: ok 59 ms  cdn.discordapp.com: ok 54 ms
  tlsrec-sni-one-segment   discord.com: ok 57 ms  gateway.discord.gg: ok 60 ms  cdn.discordapp.com: ok 57 ms
  tlsrec-multi             discord.com: ok 71 ms  gateway.discord.gg: ok 59 ms  cdn.discordapp.com: ok 62 ms
  tcp-sni                  discord.com: BLOCKED   gateway.discord.gg: BLOCKED   cdn.discordapp.com: BLOCKED

Blocked here. Works: tlsrec-sni
```

## Nasıl çalışır

DPI cihazı, TLS bağlantısının ilk kaydındaki sunucu adını (SNI) okur. TRustDPI, uygulamanın gönderdiği
ClientHello'yu **iki TLS kaydına** böler; kesim noktası sunucu adının ilk harfinden hemen sonradır
(ByeDPI'daki `--tlsrec 1+s`). Böylece ad hiçbir kayıtta tam olarak görünmez. TLS bu bölmeye izin verir
(RFC 8446 §5.1). Sunucu aynı ClientHello'yu okur, el sıkışma değişmez. Sonrasında TRustDPI baytlara
dokunmadan aktarır; şifreli trafiği okuyamaz.

- **Port 80** (düz HTTP): `Host:` başlığı `hOSt:` olarak gönderilir. Başlık adları büyük/küçük harfe
  duyarlı değildir, ama filtre bunu yakalamaz.
- **DNS**: adlar Cloudflare ve Google DNS'ine IP adresi üzerinden **DNS over HTTPS** ile sorulur;
  servis sağlayıcının DNS'i araya giremez.
- **Sistem proxy ayarı**: Windows'un "kurulum betiği kullan" (PAC) ayarı TRustDPI'ın PAC dosyasına
  yönlendirilir. "Tüm siteler" modunda yerel ağ dışındaki her adres TRustDPI'dan geçer; "Yalnızca
  listedeki siteler" modunda yalnızca listedekiler. Bölünmüş ClientHello geçerli TLS olduğu için engelli
  olmayan siteler etkilenmez; ölçümde Google, GitHub, YouTube ve Wikipedia TRustDPI üzerinden normal açıldı,
  büyük bir indirme de aynı hızda geldi.

Dört yöntem var ve TRustDPI her açılışta hepsini aynı anda dener:

| Yöntem | Ne yapar |
| --- | --- |
| `tlsrec-sni` (varsayılan) | 2 TLS kaydı, ayrı TCP paketlerinde |
| `tlsrec-sni-one-segment` | 2 TLS kaydı, tek pakette |
| `tlsrec-multi` | 4 TLS kaydı (ad ortadan da bölünür) |
| `tcp-sni` | Tek kayıt, ad noktasında iki TCP paketine bölünür |

Aralık 2026'da Türk Telekom hattında TLS kaydı bölmek işe yarıyor, TCP bölmek yaramıyor.

**Takılan bağlantı kendiliğinden düzelir.** Filtre her ClientHello'yu aynı şekilde durdurmuyor; seçili
yöntem bazen bir sunucuda tutmayabiliyor. Sunucu ClientHello'ya 4 saniye içinde cevap vermezse (bağlantı
sıfırlanır, kapanır ya da sessiz kalırsa) TRustDPI aynı ClientHello'yu yeni bir bağlantıyla diğer TLS kaydı
yöntemleriyle tekrar gönderir. Uygulamanın TLS'i henüz başlamadığı için bir şey kaybolmaz, Discord
bekleyip durmaz. İşe yarayan yöntem o sunucu için 10 dakika önce denenir. Ölçüm: engellenen `tcp-sni`
seçiliyken discord.com 0,23 saniyede açıldı, TRustDPI tek paket yöntemine kendisi geçti.

**Bölünmüş ClientHello'yu kabul etmeyen siteler.** Bazı sunucular birkaç TLS kaydına bölünmüş
ClientHello'yu kabul etmiyor: temizmama.com hata (TLS alert) döndürüyor; Microsoft'un sunucuları
(login.microsoftonline.com, bing.com, …) tarayıcının büyük ClientHello'suna hiç cevap vermiyor. Sunucu
hata döndürürse TRustDPI ClientHello'yu tek kayıt hâlinde (`tcp-sni`), o da olmazsa olduğu gibi gönderir.
Listede olmayan bir site (tüm siteler modu) 2,5 saniye sessiz kalırsa da aynısı yapılır. Listedeki
siteler için sessizlik filtre demek olduğundan önce diğer TLS kaydı yöntemleri denenir. Sunucunun
istediği yol 6 saat hatırlanır, yani yalnızca ilk bağlantı bekler.

Şifreli DNS bir an cevap vermezse o adın son bilinen adresi kullanılır, servis sağlayıcının DNS'ine
hemen düşülmez.

## Yavaş indirmeler: HTTP → HTTPS yükseltme

Türk Telekom şifresiz HTTP (port 80) indirmelerini çok yavaşlatıyor. Aralık 2026'da aynı hatta aynı dosya:

| dl.google.com'dan 150 MB | Hız |
| --- | --- |
| HTTP, doğrudan | 0,31 MB/s |
| HTTPS, doğrudan | 62,6 MB/s |
| HTTP, TRustDPI üzerinden (yükseltme açık) | **71 MB/s** |

WARP gibi VPN'ler trafiği şifrelediği için bu yavaşlatmaya takılmaz. TRustDPI ise tünel kurmadan aynı sonucu
alır: bir uygulama `http://` ile dosya istediğinde, TRustDPI aynı dosyayı aynı sunucudan HTTPS ile çeker ve
uygulamaya verir. Google, Fastly, Akamai, Cloudflare gibi çoğu dağıtım sunucusu iki yolu da destekler.
Sunucuda HTTPS yoksa ya da HTTPS'te hata dönerse TRustDPI eskisi gibi HTTP ile alır ve o sunucuyu 10 dakika
boyunca yeniden denemez. Yalnızca GET ve HEAD istekleri yükseltilir; kaldığı yerden devam eden indirmeler
(Range) de çalışır.

Windows proxy ayarı açıkken tüm `http://` adresleri (yerel ağ hariç) TRustDPI'dan geçer. Windows proxy
ayarına uymayan programlar (bazı oyun başlatıcıları gibi) bundan yararlanamaz; onlara TRustDPI'ı HTTP ya da
SOCKS5 proxy olarak elle verebilirsin. **Ayarlar → HTTP indirmelerini HTTPS'e yükselt** ile kapatılabilir.

## WARP: tüm trafik şifreli

Bazı programlar (oyun başlatıcıları gibi) Windows proxy ayarına hiç bakmaz; sesli sohbetin sesi (UDP) de
proxy'den geçmez. Bunlar için TRustDPI, bilgisayarında kurulu Cloudflare WARP uygulamasını kullanır:
Uygulamalar'daki **WARP** kartından ya da bildirim alanı simgesinin menüsünden tek tıkla bağlanır ve kesilir.
Sürücü kurmaz, yönetici izni istemez; tüneli Cloudflare'in kendi uygulaması kurar. WARP kurulu değilse
kart indirme bağlantısını gösterir ([one.one.one.one](https://one.one.one.one/), ücretsiz).

Aralık 2026'da aynı hatta, bir oyun başlatıcısının Windows proxy ayarını kullanmayan indirmesi WARP
kapalıyken 5,5 MB/s, WARP açıkken ~104 MB/s indirdi. dl.google.com'dan şifresiz HTTP indirmesi 0,29
MB/s'den 25,7 MB/s'ye çıktı.

Komut satırından: `gecit --warp on`, `gecit --warp off`, `gecit --warp status`.

## SSS

**SplitWire'ı kaldırdım, Discord "güncellemeler denetleniyor"da kalıyor?** SplitWire'ın dnscrypt-proxy'si
gidince Türk Telekom'un DNS'i discord.com'u engel sayfasına (195.175.254.2) çözer. TRustDPI 0.5.0'dan beri
adları her zaman şifreli DNS ile sorar ve engel sayfası adreslerini reddeder; ayrıca Windows'un sabit proxy
ayarını da kendine yönlendirir, çünkü Discord'un güncelleyicisi PAC'ı değil bu ayarı okur. TRustDPI'ı
güncelle ve Discord'u yeniden aç.

**Mac'te tarayıcıda açılıyor ama Discord uygulaması "Checking for updates"te kalıyor?** Discord'un Mac'teki
güncelleyicisi PAC'ı ve `--proxy-server`'ı okumaz; engele takılınca uygulama hiç açılmaz. TRustDPI 0.11.2'den beri
macOS'un HTTPS proxy ayarını da kendine yönlendirir ve **TRustDPI ile yeniden başlat** Discord'a `HTTPS_PROXY`
verir. TRustDPI'ı güncelle, Discord'u `Cmd+Q` ile kapatıp aç; yine kalırsa Uygulamalar'dan TRustDPI ile yeniden
başlat. Kendi HTTPS proxy'n açıksa TRustDPI ona dokunmaz.

**Sesli sohbet çalışıyor mu?** Ses bağlantısının kurulumu (WebSocket) TRustDPI'dan geçer. Ses akışı UDP
ile doğrudan gider. Servis sağlayıcın Discord'un ses sunucularının UDP trafiğini de engelliyorsa
TRustDPI bunu aşamaz; o durumda WireGuard/WARP tabanlı bir çözüm gerekir.

**Hiçbir yöntem işe yaramadı?** Servis sağlayıcın yalnızca adları değil Discord'un IP adreslerini de
engelliyor olabilir. Bu tür bir engeli hiçbir DPI aşım aracı aşamaz; VPN gerekir.

**Güvenli mi?** TRustDPI yalnızca `127.0.0.1` adresini dinler, dışarıdan erişilemez. TLS şifrelemesine
dokunmaz, trafiği okuyamaz. Kaynak kodu açıktır; yaklaşık 2000 satır Rust.

**Roblox oyunu?** Liste tarayıcıdaki roblox.com içindir. Oyun istemcisi Windows proxy ayarını
kullanmaz.

**TRustDPI çökerse ya da elektrik giderse internetim gider mi?** Hayır. TRustDPI açıkken Windows'un proxy
ayarı TRustDPI'ı gösterir; TRustDPI beklenmedik şekilde kapanırsa (çökme, Görev Yöneticisi'nden sonlandırma)
yanında çalışan küçük bir bekçi ayarı hemen eski hâline getirir. Elektrik kesilir ya da Windows çökerse
bir sonraki oturum açılışında TRustDPI başlamazsa ayar 20 saniye içinde geri alınır. Kurulum dosyası açık
TRustDPI'ı kapatırken de ayarı geri alır. Elle düzeltmek için: `gecit --restore-proxy`.

**Çalışmıyor, nasıl yardım isterim?** Ayarlar → Sorun giderme → **Tanılama raporu**'na bas ve **Kopyala**,
sonra mesajına yapıştır (ya da komut satırında `gecit --report`). Raporda servis sağlayıcının adı, DNS'in
engel sayfası verip vermediği, dört yöntemin bu bağlantıdaki sonucu, WARP ve Discord'un durumu var.
Ziyaret ettiğin siteler ve IP adresin yok. Durum sayfasında Discord'a ulaşılamıyorsa rapor düğmesi orada
da çıkar.

**Bilgisayar açılınca Discord TRustDPI'dan önce açılıyor?** Windows oturum açılışında Discord'u ve TRustDPI'ı
aynı anda başlatır. Discord önce açılırsa proxy ayarını okuyamaz ve "güncellemeler denetleniyor"da kalır.
TRustDPI bunu fark edip Discord'u kendi üzerinden, simge durumunda yeniden başlatır (yalnızca oturum
açılışında, Discord TRustDPI'dan en fazla 2 dakika önce açıldıysa). TRustDPI'ı elle açtığında Discord'u kendisi
kapatmaz; Durum sayfasında **TRustDPI ile yeniden başlat** düğmesi çıkar. Ayarlar → Başlangıç'tan kapatılabilir.

**Wi-Fi'dan telefon hotspot'una geçince?** TRustDPI ağ değişikliğini birkaç saniyede fark eder (WARP'ın açılıp
kapanması ve uykudan başka bir ağda uyanma dahil), eski ağda öğrendiklerini bırakır ve yöntemleri yeniden
test eder. Durum sayfasında "Ağ değişti, yeniden test edildi" yazar.

**Güvenlik.** TRustDPI yalnızca bu bilgisayardan gelen bağlantıları kabul eder. Ad üzerinden ev ağındaki
adreslere (modem sayfası gibi) bağlanmaz: kötü niyetli bir site bu yolla tarayıcının korumasını aşmaya
çalışabilirdi. Böyle bir adı açman gerekirse Siteler → **TRustDPI'dan geçmesin** listesine ekle. PAC dosyası
yalnızca bu bilgisayarın kendi adlarıyla istenince verilir. `hosts` dosyasındaki kayıtlar TRustDPI'dan geçerken de
geçerlidir: orada `0.0.0.0` ile engellediğin adlar engelli kalır, kendi yazdığın yerel adlar çalışır.

**Bilinen sınırlar.** Şirket ağı gibi internete yalnızca kendi proxy'siyle çıkılan yerlerde TRustDPI o proxy'yi
kullanmaz; orada sistem proxy'sini kapat. "Discord'u TRustDPI ile yeniden başlat" ile açılan Discord, TRustDPI
kapatılınca Discord yeniden açılana kadar bağlanamaz. Oyunların ve sesli sohbetin UDP trafiği TRustDPI'dan
geçmez (WARP ile geçer).

**Kaldırmak?** TRustDPI'ı kapat (ayar geri döner), "Windows açılınca başlat" açıksa önce kapat, sonra
exe'yi sil. Ayarlar `%APPDATA%\Gecit` klasöründedir.

## Kaynaktan derleme

```powershell
npm ci
npx tauri build                  # setup: src-tauri\target\release\bundle\nsis\
npx tauri build --no-bundle      # yalnızca exe: src-tauri\target\release\gecit.exe
cd src-tauri; cargo test
```

Gerekenler: Rust 1.80+ (MSVC), Node.js 20+. Arayüz React + Material UI (`src/`), motor ve Windows
entegrasyonu Rust (`src-tauri/src/`). Pencere Windows 10/11'de yerleşik WebView2 ile çizilir.
`npm run dev` arayüzü örnek verilerle tarayıcıda açar.

## Teşekkürler

[ByeDPI](https://github.com/hufrea/byedpi) (TLS kaydı bölme fikri),
[SplitWire-Turkey](https://github.com/cagritaskn/SplitWire-Turkey) (Türkiye için yöntemleri bir araya
getirdiği için), [zapret](https://github.com/bol-van/zapret), [GoodbyeDPI](https://github.com/ValdikSS/GoodbyeDPI).
TRustDPI bu projelerden kod içermez.

Yapımcı: [Emirhan Kızıloğlu](https://emirhankiziloglu.com) · Lisans: [MIT](LICENSE).

---

<a id="english"></a>
## English

**TRustDPI** ("passage" in Turkish) gets Discord and other SNI-filtered sites past Turkey's DPI from one
small Rust program: no services, drivers, DLL injection or administrator rights.

- A local SOCKS5 + HTTP proxy (`127.0.0.1:10801`) that sends each connection's TLS ClientHello split
  into two TLS records at the server name (ByeDPI's `--tlsrec 1+s`), disguises the `Host` header of
  plain HTTP, and resolves names over DNS over HTTPS.
- Tests four strategies against Discord's API, gateway and CDN at once on every start (about a
  second, versus minutes for blockcheck) and uses the one that works. A ClientHello the server
  doesn't answer within 4 seconds (reset, closed or silent) is sent again on a new connection with the
  other TLS-record strategies, before the app notices; what worked is used first for that server.
  Servers that refuse a ClientHello split into TLS records (an alert, as temizmama.com sends, or
  silence, as Microsoft's do with a browser's ClientHello) get it in one record, then as it is; a site
  off the list gets that after 2.5 seconds of silence.
- Points Windows' proxy setting (a PAC file) at itself for every site by default, like SplitWire's ByeDPI
  tunnel, with no list to keep (local addresses go directly); a "listed sites only" mode is still there.
  Restores the setting on exit.
  Browsers and Discord follow it; **Discord → Restart with TRustDPI** also starts Discord with
  `--proxy-server`.
- A site test ("A site won't open?": tried every way, with the next step) and, in all-sites mode, a list of
  sites that never go through TRustDPI (a bank, a work VPN).
- A Material UI window (Tauri 2 + React): a status page with a one-line verdict and per-service reachability,
  strategy results, a site list with presets, light and dark themes, Turkish, English, Russian and Spanish,
  and a notification-area icon. No list of visited sites is kept: only counts and when Discord's traffic last
  went through.
- HTTP → HTTPS upgrade: Türk Telekom throttles plain HTTP downloads (0.31 MB/s measured, 62 MB/s for the
  same file over HTTPS). TRustDPI fetches `http://` downloads from the same server over HTTPS (71 MB/s through
  TRustDPI), falling back to HTTP when the server can't.
- WARP: connects and disconnects the installed Cloudflare WARP client from the dashboard or the tray
  menu, for programs that ignore Windows' proxy setting and for voice chat (a game launcher went from
  5.5 MB/s to ~104 MB/s on the same line).
- Updates itself: it checks GitHub at start and twice a day, and with one click downloads the new
  version, verifies it against the published SHA-256, installs it and reopens (setup, portable exe and
  Mac app alike).
- Never leaves Windows without internet: a small guard process puts the proxy setting back if TRustDPI
  crashes or is ended from Task Manager, a RunOnce entry does it at the next sign-in after a power cut
  (unless TRustDPI starts), and the setup does it when it closes a running TRustDPI. The setting to put back
  is saved before TRustDPI changes it.
- At sign-in, a Discord that started before TRustDPI (so without the proxy setting, stuck at "checking for
  updates") is restarted through TRustDPI, in the tray; opened by hand, TRustDPI only offers it.
- Tests the methods again when the network changes (Wi-Fi, a phone's hotspot, a cable, WARP, waking up
  elsewhere), forgetting what it learned on the old one.
- Respects the hosts file (DoH never reads it): a name blocked there with 0.0.0.0 stays blocked through
  TRustDPI, a name pinned to a local address keeps working.
- Doesn't connect to this PC or the home network through a name (a website could use that to reach the
  modem past the browser's guard); the PAC file is served only under this PC's own names.
- A diagnostic report to paste when asking for help (Settings → Troubleshooting, or `gecit --report`):
  the ISP's name, whether its DNS hands out a block page, each method's result, WARP and Discord. No
  visited site and no IP address in it.
- `gecit --check`, `gecit --serve`, `gecit --restore-proxy`, `gecit --warp on|off|status`,
  `gecit --update`, `gecit --report` for the command line.

Voice audio (UDP) goes directly, and blocks on Discord's IP addresses can't be bypassed this way.

**macOS** (Apple Silicon and Intel, macOS 11+): paste this into Terminal. It installs or updates TRustDPI
without the "Apple could not verify" warning a browser download gets, since the app isn't notarized:

```bash
curl -fsSL https://raw.githubusercontent.com/emirhankiziloglu/trustdpi/main/install-macos.sh | bash
```

If you already downloaded the `.dmg`, use **System Settings → Privacy & Security → Open Anyway**, or run
`xattr -dr com.apple.quarantine /Applications/Gecit.app`.

Made by [Emirhan Kızıloğlu](https://emirhankiziloglu.com) · MIT license.
