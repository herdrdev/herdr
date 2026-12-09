# herdr


<p align="center">
  <img src="assets/logo.png" alt="herdr" width="100" />
</p>

<p align="center">
  <a href="https://herdr.dev">herdr.dev</a> · <a href="#التثبيت">التثبيت</a> · <a href="https://herdr.dev/docs/quick-start/">البداية السريعة</a> · <a href="https://herdr.dev/docs/">التوثيق</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · العربية
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-666666?labelColor=333333" alt="Apache 2.0 license" /></a>
  <a href="https://github.com/herdrdev/herdr/releases"><img src="https://img.shields.io/github/downloads/herdrdev/herdr/total?labelColor=333333&color=666666" alt="total GitHub release downloads" /></a>
  <a href="https://github.com/herdrdev/herdr/stargazers"><img src="https://img.shields.io/github/stars/herdrdev/herdr?labelColor=333333&color=666666&logo=github" alt="GitHub stars" /></a>
  <a href="https://github.com/herdrdev/herdr/releases/latest"><img src="https://img.shields.io/github/v/release/herdrdev/herdr?label=release&labelColor=333333&color=666666" alt="latest stable release" /></a>
  <a href="https://formulae.brew.sh/formula/herdr"><img src="https://img.shields.io/homebrew/v/herdr?label=homebrew&labelColor=333333&color=666666" alt="Homebrew version" /></a>
  <a href="https://x.com/herdrdev"><img src="https://img.shields.io/badge/follow-%40herdrdev-000000?logo=x&logoColor=white" alt="follow @herdrdev on X" /></a>
</p>

---

https://github.com/user-attachments/assets/043ec09f-4bdd-41d5-aee0-8fda6b83e267

<div dir="rtl">

**بيئة التشغيل التي تعيش عليها وكلاء البرمجة (Coding Agents) الخاصة بك.**

- **افصل الاتصال دون إيقاف العمل** — يُبقي `herdr` الطرفيات (Terminals) قيد التشغيل في خادم خلفي عند إغلاق العميل أو فقدان اتصال SSH. بعد إعادة تشغيل الخادم أو الجهاز، يستعيد `herdr` التخطيط المحفوظ ويمكنه استئناف جلسات الوكلاء المدعومة؛ أما العمليات الأصلية فلا تستمر. [حالة الجلسة ←](https://herdr.dev/docs/session-state/)
- **عدة أجهزة، نافذة واحدة** — اجمع عملك المحلي وأجهزة SSH المحفوظة معاً، مع قائمة وكلاء موحدة وإعادة اتصال مستقلة لكل جهاز. [الأجهزة البعيدة ←](https://herdr.dev/docs/connecting-machines/)
- **لا تبحث أبداً عن الوكيل المتوقف** — يتم تمييز كل جزء (Pane) بحالته: يعمل (working)، محجوب/ينتظر رداً (blocked)، أو خامل (idle). عندما يتوقف أحد الوكلاء ويحتاج إلى إجابة، يخبرك `herdr` بذلك فوراً.
- **مصمم أصلاً للوكلاء (Agent-native)** — تتحكم الوكلاء في `herdr` عبر واجهة سطر الأوامر (CLI) وواجهة برمجة المقبس (Socket API): يمكنها إنشاء أجزاء جديدة، وتوجيه الأوامر لبعضها البعض، والانتظار حتى يتوقف وكيل آخر فعلياً لطلب التدخل. [مهارة الوكيل ←](https://herdr.dev/docs/agent-skill/)
- **يُشغّل الأدوات التي تستخدمها بالفعل** — يدعم Claude Code و Codex و Cursor و OpenCode و Grok وغيرها. لا يقوم `herdr` بتغليفها أو استبدالها، بل يدير طرفياتها مباشرة. هل تبني وكيلاً خاصاً بك؟ [أضف دعم herdr ←](https://herdr.dev/docs/add-herdr-support/)
- **لوحة المفاتيح والفأرة، كلاهما مدعوم بالكامل** — اختصارات بادئة بأسلوب `tmux` *بالإضافة* إلى النقر والسحب وتقسيم النوافذ بالفأرة. اختر ما يناسب اللحظة، لا ما تفرضه الأداة.
- **الإضافات (Plugins)** — وسّع قدرات الأجزاء وسير العمل. [تصفح المتجر ←](https://herdr.dev/plugins/)
- **ملف تنفيذي واحد بلغة Rust، بدون Electron** — يعمل داخل أي طرفية تستخدمها حالياً.

---

## التثبيت

<div dir="ltr">

```bash
curl -fsSL [https://herdr.dev/install.sh](https://herdr.dev/install.sh) | sh