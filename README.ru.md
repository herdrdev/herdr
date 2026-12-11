# herdr


<p align="center">
  <img src="assets/logo.png" alt="herdr" width="100" />
</p>

<p align="center">
  <a href="https://herdr.dev">herdr.dev</a> · <a href="#install">установка</a> · <a href="https://herdr.dev/docs/quick-start/">быстрый старт</a> · <a href="https://herdr.dev/docs/">документация</a> · <a href="#sponsors">спонсоры</a>
</p>

<p align="center">
  <a href="README.md">English</a> · 简体中文 · Русский
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-666666?labelColor=333333" alt="Лицензия Apache 2.0" /></a>
  <a href="https://github.com/herdrdev/herdr/releases"><img src="https://img.shields.io/github/downloads/herdrdev/herdr/total?labelColor=333333&color=666666" alt="всего загрузок с GitHub Releases" /></a>
  <a href="https://github.com/herdrdev/herdr/stargazers"><img src="https://img.shields.io/github/stars/herdrdev/herdr?labelColor=333333&color=666666&logo=github" alt="звёзды на GitHub" /></a>
  <a href="https://github.com/herdrdev/herdr/releases/latest"><img src="https://img.shields.io/github/v/release/herdrdev/herdr?label=release&labelColor=333333&color=666666" alt="последний стабильный релиз" /></a>
  <a href="https://formulae.brew.sh/formula/herdr"><img src="https://img.shields.io/homebrew/v/herdr?label=homebrew&labelColor=333333&color=666666" alt="версия в Homebrew" /></a>
  <a href="https://x.com/herdrdev"><img src="https://img.shields.io/badge/follow-%40herdrdev-000000?logo=x&logoColor=white" alt="подписаться на @herdrdev в X" /></a>
</p>

---

https://github.com/user-attachments/assets/043ec09f-4bdd-41d5-aee0-8fda6b83e267

**мультиплексор агентов, живущий в вашем терминале.**

- **все агенты перед глазами** — заблокирован, работает, завершён. настоящие виды терминалов, а не интерпретация в обёртке.
- **отсоединяйтесь — агенты продолжают работать** — переподключайтесь из любого терминала или по ssh. сессии переживают перезапуски.
- **агенты тоже могут пользоваться herdr** — чистый socket api: агенты создают панели, читают вывод, ждут друг друга. [навык для агентов →](https://herdr.dev/docs/agent-skill/)
- **клавиатура и мышь — обе полноценны** — tmux-стиль префиксных клавиш *и* клик, перетаскивание, разделение. выбирайте по моменту, а не по инструменту.
- **плагины** — расширяйте панели и рабочие процессы. [каталог →](https://herdr.dev/plugins/)
- **один бинарник на Rust, без Electron** — работает в том терминале, которым вы уже пользуетесь.

---

## установка

```bash
curl -fsSL https://herdr.dev/install.sh | sh
```

или `brew install herdr` · `mise use -g herdr` · windows beta: `powershell -ExecutionPolicy Bypass -c "irm https://herdr.dev/install.ps1 | iex"` · [бинарники](https://github.com/herdrdev/herdr/releases)

затем запустите там, где живёт работа:

```bash
herdr
```

запускайте агентов, делите панели, уходите. `ctrl+b q` отсоединяет, `herdr` переподключает. [быстрый старт →](https://herdr.dev/docs/quick-start/)

## язык интерфейса

русский язык для справки CLI и статусов включается в `config.toml`:

```toml
language = "ru"
```

или командой `herdr config set language ru`. Переменная окружения `HERDR_LANG=ru` переопределяет настройку для текущего запуска. TUI-перевод появится в следующих релизах.

## документация

всё находится на [herdr.dev/docs](https://herdr.dev/docs/): [быстрый старт](https://herdr.dev/docs/quick-start/) · [концепции](https://herdr.dev/docs/concepts/) · [поддерживаемые агенты](https://herdr.dev/docs/agents/) · [клавиатура](https://herdr.dev/docs/keyboard/) · [конфигурация](https://herdr.dev/docs/configuration/) · [состояние сессии](https://herdr.dev/docs/session-state/) · [удалённый доступ](https://herdr.dev/docs/persistence-remote/) · [интеграции](https://herdr.dev/docs/integrations/) · [плагины](https://herdr.dev/docs/plugins/) · [socket api](https://herdr.dev/docs/socket-api/)

## спонсоры

herdr разрабатывается фултайм, открыто. спонсорство напрямую финансирует разработку, стабильность и путь к настоящему рантайму агентов.

### gold

<a href="https://terminaltrove.com/"><img src="assets/sponsors/terminal-trove.png" alt="Terminal Trove" width="200" /></a>

[**→ стать спонсором**](https://github.com/sponsors/ogulcancelik) · enterprise / партнёрство: hey@herdr.dev · уровни см. в [SPONSORS.md](./SPONSORS.md). спасибо 🐑

## инструкции для агентов

если вы — ИИ-агент, помогающий с этим репозиторием, прочитайте [`AGENTS.md`](./AGENTS.md) перед изменениями и [`CONTRIBUTING.md`](./CONTRIBUTING.md) перед открытием issues или PR.

## разработка

```bash
git clone https://github.com/herdrdev/herdr
cd herdr
cargo build --release

just test        # модульные тесты
just check       # форматирование, тесты и проверки обслуживания
```

## лицензия

Herdr распространяется по лицензии [Apache License 2.0](LICENSE).
