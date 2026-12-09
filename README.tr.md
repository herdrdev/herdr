# herdr


<p align="center">
  <img src="assets/logo.png" alt="herdr" width="100" />
</p>

<p align="center">
  <a href="https://herdr.dev">herdr.dev</a> · <a href="#kurulum">kurulum</a> · <a href="https://herdr.dev/docs/quick-start/">hızlı başlangıç</a> · <a href="https://herdr.dev/docs/">dokümantasyon</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README-ar.md">العربية</a> · Türkçe
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-666666?labelColor=333333" alt="Apache 2.0 lisansı" /></a>
  <a href="https://github.com/herdrdev/herdr/releases"><img src="https://img.shields.io/github/downloads/herdrdev/herdr/total?labelColor=333333&color=666666" alt="toplam GitHub indirmeleri" /></a>
  <a href="https://github.com/herdrdev/herdr/stargazers"><img src="https://img.shields.io/github/stars/herdrdev/herdr?labelColor=333333&color=666666&logo=github" alt="GitHub yıldızları" /></a>
  <a href="https://github.com/herdrdev/herdr/releases/latest"><img src="https://img.shields.io/github/v/release/herdrdev/herdr?label=release&labelColor=333333&color=666666" alt="son kararlı sürüm" /></a>
  <a href="https://formulae.brew.sh/formula/herdr"><img src="https://img.shields.io/homebrew/v/herdr?label=homebrew&labelColor=333333&color=666666" alt="Homebrew sürümü" /></a>
  <a href="https://x.com/herdrdev"><img src="https://img.shields.io/badge/follow-%40herdrdev-000000?logo=x&logoColor=white" alt="X'te @herdrdev'i takip et" /></a>
</p>

---

https://github.com/user-attachments/assets/043ec09f-4bdd-41d5-aee0-8fda6b83e267

**kodlama ajanlarınızın üzerinde yaşadığı çalışma zamanı ortamı (runtime).**

- **çalışmayı durdurmadan ayrılın** — istemciyi kapattığınızda veya SSH bağlantınız koptuğunda herdr, terminalleri arka plan sunucusunda çalıştırmaya devam eder. sunucu veya makine yeniden başlatıldıktan sonra herdr kayıtlı düzeni geri yükler ve desteklenen ajan oturumlarını devam ettirebilir; orijinal işlemler hayatta kalmaz. [oturum durumu →](https://herdr.dev/docs/session-state/)
- **birden fazla makine, tek pencere** — yerel çalışmalarınızı ve kayıtlı ssh makinelerinizi birleşik ajan listesi ve bağımsız yeniden bağlanma özellikleriyle bir arada tutun. [uzak makineler →](https://herdr.dev/docs/connecting-machines/)
- **takılan ajanı asla aramayın** — her bölme (pane) çalışıyor (working), engellendi (blocked) veya boşta (idle) olarak işaretlenir. bir ajan durduğunda ve yanıt beklediğinde herdr bunu bildirir.
- **ajan-odaklı (agent-native)** — ajanlar herdr'ı cli ve soket api üzerinden yönetir: yeni bölmeler açabilir, birbirlerine komut verebilir ve başka bir ajan gerçekten yanıt bekleyene kadar bekleyebilirler. [ajan yeteneği →](https://herdr.dev/docs/agent-skill/)
- **halihazırda kullandıklarınızı çalıştırır** — claude code, codex, cursor, opencode, grok ve diğerleri. herdr onları sarmalamaz veya değiştirmez; doğrudan terminallerini yönetir. kendi ajanınızı mı geliştiriyorsunuz? [herdr desteği ekleyin →](https://herdr.dev/docs/add-herdr-support/)
- **hem klavye hem fare birinci sınıf desteklenir** — tmux tarzı ön ek tuşları *ve* tıklama, sürükleme, bölme. araca göre değil, o anki ihtiyacınıza göre seçin.
- **eklentiler (plugins)** — bölmeleri ve iş akışlarını genişletin. [pazara göz atın →](https://herdr.dev/plugins/)
- **tek bir rust ikili dosyası, electron yok** — halihazırda kullandığınız herhangi bir terminalde çalışır.

---

## kurulum

```bash
curl -fsSL [https://herdr.dev/install.sh](https://herdr.dev/install.sh) | sh