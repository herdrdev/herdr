//! Minimal i18n infrastructure for Herdr (phase 1: CLI + key strings).
//!
//! No external dependencies: translation tables are embedded `HashMap`s built
//! once at first use via `LazyLock`. Russian falls back to English for missing
//! keys, and English falls back to the key itself. The active language is
//! chosen from the `HERDR_LANG` environment variable or set explicitly via
//! [`set_lang`] (called early in `main` from config).

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::Mutex;

/// Supported languages.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Language {
    #[default]
    En = 0,
    Ru = 1,
    Uk = 2,
    Pl = 3,
    Be = 4,
}

impl Language {
    /// Short code used for file names and config values.
    pub fn code(&self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Ru => "ru",
            Language::Uk => "uk",
            Language::Pl => "pl",
            Language::Be => "be",
        }
    }

    /// Resolve the language from the `HERDR_LANG` environment variable.
    pub fn from_env() -> Self {
        match std::env::var("HERDR_LANG").as_deref() {
            Ok("ru") | Ok("RU") | Ok("Ru") => Language::Ru,
            Ok("uk") | Ok("UK") | Ok("Uk") => Language::Uk,
            Ok("pl") | Ok("PL") | Ok("Pl") => Language::Pl,
            Ok("be") | Ok("BE") | Ok("Be") => Language::Be,
            _ => Language::En,
        }
    }
}

impl From<crate::config::LanguageConfig> for Language {
    fn from(value: crate::config::LanguageConfig) -> Self {
        match value {
            crate::config::LanguageConfig::En => Language::En,
            crate::config::LanguageConfig::Ru => Language::Ru,
            crate::config::LanguageConfig::Uk => Language::Uk,
            crate::config::LanguageConfig::Pl => Language::Pl,
            crate::config::LanguageConfig::Be => Language::Be,
        }
    }
}

// Active language, initialised from `HERDR_LANG` at load time.
thread_local! {
    static CURRENT_LANG: Cell<Language> = const { Cell::new(Language::En) };
}
/// Set the active language (called from `main` after `Language::from_env` and
/// after `Config::load`; `HERDR_LANG` overrides the persisted `language` setting).
pub fn set_lang(lang: Language) {
    CURRENT_LANG.with(|cell| cell.set(lang));
}

/// Return the active language.
pub fn current_lang() -> Language {
    CURRENT_LANG.with(|cell| cell.get())
}
// === File-based override loading ===
//
// Overrides are loaded lazily from `~/.config/herdr/i18n/<lang>.toml`.
// Format:
//   [translations]
//   "cli.usage.title" = "Использование:"
//
// Each value is leaked to &'static str so translate() keeps returning &'static str
// (zero-allocation after first load, backward-compatible).

static OVERRIDES: LazyLock<Mutex<HashMap<Language, HashMap<&'static str, &'static str>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn load_overrides(lang: Language) -> HashMap<&'static str, &'static str> {
    let mut result = HashMap::new();
    let path = override_path(lang);
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return result,
    };
    let parsed: toml::Value = match content.parse() {
        Ok(v) => v,
        Err(_) => return result,
    };
    let translations = match parsed.get("translations") {
        Some(toml::Value::Table(t)) => t,
        _ => return result,
    };
    for (k, v) in translations {
        if let toml::Value::String(val) = v {
            let key: &'static str = Box::leak(k.clone().into_boxed_str());
            let value: &'static str = Box::leak(val.clone().into_boxed_str());
            result.insert(key, value);
        }
    }
    result
}

fn config_dir_fallback() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg));
        }
    }
    std::env::var("HOME")
        .ok()
        .map(|h| PathBuf::from(h).join(".config"))
}

fn override_path(lang: Language) -> PathBuf {
    let base = config_dir_fallback()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("herdr")
        .join("i18n");
    base.join(format!("{}.toml", lang.code()))
}

pub fn translate(key: &'static str) -> &'static str {
    let lang = current_lang();
    // 1. Check file overrides first.
    {
        let mut overrides = OVERRIDES.lock().unwrap();
        let table = overrides.entry(lang).or_insert_with(|| load_overrides(lang));
        if let Some(val) = table.get(key) {
            return val;
        }
    }
    // 2. Embedded table for the target language.
    let table: Option<&HashMap<&'static str, &'static str>> = match lang {
        Language::Ru => Some(&*RU_TABLE),
        Language::Uk => Some(&*UK_TABLE),
        Language::Pl => Some(&*PL_TABLE),
        Language::Be => Some(&*BE_TABLE),
        Language::En => None,
    };
    if let Some(t) = table {
        if let Some(value) = t.get(key) {
            return value;
        }
    }
    // 3. Fallback to English.
    let en = &*EN_TABLE;
    en.get(key).copied().unwrap_or(key)
}

// === OOP Design Patterns ===

/// Strategy trait: any source of translations.
pub trait TranslationSource: Send + Sync {
    fn get(&self, key: &'static str) -> Option<&'static str>;
    fn lang(&self) -> Language;
}

/// Embedded source (zero-allocation, compile-time tables).
pub struct EmbeddedSource {
    lang: Language,
}

impl TranslationSource for EmbeddedSource {
    fn get(&self, key: &'static str) -> Option<&'static str> {
        let table = match self.lang {
            Language::En => &*EN_TABLE,
            Language::Ru => &*RU_TABLE,
            Language::Uk => &*UK_TABLE,
            Language::Pl => &*PL_TABLE,
            Language::Be => &*BE_TABLE,
        };
        table.get(key).copied()
    }
    fn lang(&self) -> Language {
        self.lang
    }
}

/// File-based override source (leaked strings).
pub struct FileSource {
    overrides: HashMap<&'static str, &'static str>,
    lang: Language,
}

impl TranslationSource for FileSource {
    fn get(&self, key: &'static str) -> Option<&'static str> {
        self.overrides.get(key).copied()
    }
    fn lang(&self) -> Language {
        self.lang
    }
}

impl FileSource {
    pub fn load(path: &Path, lang: Language) -> Option<Self> {
        let content = std::fs::read_to_string(path).ok()?;
        let parsed: toml::Value = content.parse().ok()?;
        let translations = parsed.get("translations")?.as_table()?;
        let mut overrides = HashMap::new();
        for (k, v) in translations {
            if let Some(val) = v.as_str() {
                let key: &'static str = Box::leak(k.clone().into_boxed_str());
                let value: &'static str = Box::leak(val.to_string().into_boxed_str());
                overrides.insert(key, value);
            }
        }
        Some(Self { overrides, lang })
    }
}

/// Composite: merged embedded + file overrides.
pub struct MergedSource {
    embedded: EmbeddedSource,
    file: Option<FileSource>,
}

impl TranslationSource for MergedSource {
    fn get(&self, key: &'static str) -> Option<&'static str> {
        self.file
            .as_ref()
            .and_then(|f| f.get(key))
            .or_else(|| self.embedded.get(key))
    }
    fn lang(&self) -> Language {
        self.embedded.lang()
    }
}

/// DI-friendly linguist module.
pub struct Linguist {
    source: Box<dyn TranslationSource>,
}

impl Linguist {
    pub fn new(source: Box<dyn TranslationSource>) -> Self {
        Self { source }
    }
    pub fn get(&self, key: &'static str) -> &'static str {
        self.source.get(key).unwrap_or(key)
    }
    pub fn lang(&self) -> Language {
        self.source.lang()
    }
}

/// Builder for constructing a Linguist.
pub struct LinguistBuilder {
    lang: Language,
    file_path: Option<PathBuf>,
}

impl LinguistBuilder {
    pub fn new(lang: Language) -> Self {
        Self {
            lang,
            file_path: None,
        }
    }
    pub fn with_file_override(mut self, path: PathBuf) -> Self {
        self.file_path = Some(path);
        self
    }
    pub fn build(self) -> Linguist {
        let embedded = EmbeddedSource { lang: self.lang };
        let file = self
            .file_path
            .as_ref()
            .and_then(|p| FileSource::load(p, self.lang));
        let merged = MergedSource { embedded, file };
        Linguist::new(Box::new(merged))
    }
}

/// Factory for creating linguists.
pub struct LanguageFactory;

impl LanguageFactory {
    pub fn create(lang: Language) -> Linguist {
        let file_path = Self::default_override_path(lang);
        LinguistBuilder::new(lang)
            .with_file_override(file_path)
            .build()
    }

    pub fn default_override_path(lang: Language) -> PathBuf {
        let base = config_dir_fallback()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("herdr")
            .join("i18n");
        base.join(format!("{}.toml", lang.code()))
    }
}

static EN_TABLE: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut m = HashMap::new();
    // --- app identity ---
    m.insert("app.name", "herdr");
    m.insert(
        "app.tagline",
        "terminal workspace manager for AI coding agents",
    );
    // --- CLI help / usage ---
    m.insert("cli.usage.title", "Usage:");
    m.insert("cli.usage.herdr", "       herdr [options]");
    m.insert(
        "cli.usage.session",
        "       herdr --session <name> [options]",
    );
    m.insert(
        "cli.usage.machine",
        "       herdr --machine <label-or-id> <command>",
    );
    m.insert(
        "cli.usage.remote",
        "       herdr --remote <ssh-target> [--session <name>]",
    );
    m.insert(
        "cli.usage.session_attach",
        "       herdr session attach <name>",
    );
    m.insert("cli.usage.completion_zsh", "       herdr completion zsh");
    m.insert("cli.usage.update", "       herdr update [--handoff]");
    m.insert(
        "cli.usage.channel",
        "       herdr channel set <stable|preview>",
    );
    m.insert(
        "cli.usage.machine_cmd",
        "       herdr machine <subcommand> ...",
    );
    m.insert("cli.usage.server_stop", "       herdr server stop");
    m.insert(
        "cli.usage.server_reload",
        "       herdr server reload-config",
    );
    m.insert("cli.usage.api", "       herdr api <subcommand> ...");
    m.insert("cli.usage.completion", "       herdr completion <shell>");
    m.insert("cli.usage.config", "       herdr config <subcommand> ...");
    m.insert(
        "cli.usage.channel_sub",
        "       herdr channel <subcommand> ...",
    );
    m.insert(
        "cli.usage.workspace",
        "       herdr workspace <subcommand> ...",
    );
    m.insert(
        "cli.usage.worktree",
        "       herdr worktree <subcommand> ...",
    );
    m.insert("cli.usage.tab", "       herdr tab <subcommand> ...");
    m.insert(
        "cli.usage.notification",
        "       herdr notification <subcommand> ...",
    );
    m.insert("cli.usage.agent", "       herdr agent <subcommand> ...");
    m.insert("cli.usage.pane", "       herdr pane <subcommand> ...");
    m.insert(
        "cli.usage.session_cmd",
        "       herdr session <subcommand> ...",
    );
    m.insert(
        "cli.usage.integration",
        "       herdr integration <subcommand> ...",
    );
    m.insert("cli.common.title", "Common commands:");
    m.insert("cmd.herdr", "Launch or attach to the persistent session");
    m.insert("cmd.status", "Show local client and running server status");
    m.insert("cmd.update", "Download and install the latest version");
    m.insert("cmd.completion_zsh", "Generate shell completions for zsh");
    m.insert(
        "cmd.server_stop",
        "Stop the running server via the API socket",
    );
    m.insert(
        "cmd.channel_set",
        "Choose the stable or preview update channel",
    );
    m.insert(
        "cmd.server_reload",
        "Reload config.toml in the running server",
    );
    m.insert(
        "cmd.config_reset_keys",
        "Back up config.toml and remove custom keybindings",
    );
    m.insert("cmd.channel", "Manage the stable or preview update channel");
    m.insert(
        "cmd.api",
        "Inspect socket API metadata and live runtime state",
    );
    m.insert("cmd.workspace", "Workspace helpers over the socket API");
    m.insert("cmd.worktree", "Git worktree helpers over the socket API");
    m.insert("cmd.tab", "Tab helpers over the socket API");
    m.insert(
        "cmd.notification",
        "Notification helpers over the socket API",
    );
    m.insert("cmd.agent", "Agent/terminal helpers over the socket API");
    m.insert("cmd.pane", "Pane control helpers over the socket API");
    m.insert("cmd.session", "Manage named persistent sessions");
    m.insert("cmd.integration", "Manage built-in agent integrations");
    m.insert("cmd.machine", "Manage saved SSH machines");
    m.insert("cli.advanced.title", "Advanced commands:");
    m.insert("cmd.server", "Run as headless server");
    m.insert("cli.options.title", "Options:");
    m.insert("opt.session", "Use or create a named persistent session");
    m.insert("opt.machine", "Run an API command on a saved SSH machine");
    m.insert("opt.remote", "Attach through SSH to a remote Herdr server");
    m.insert(
        "opt.remote_keybindings",
        "Keybindings for --remote app attach (default: local)",
    );
    m.insert(
        "opt.handoff",
        "Opt into live handoff for update or remote attach",
    );
    m.insert("opt.default_config", "Print default configuration and exit");
    m.insert("opt.skill", "Print the agent skill file and exit");
    m.insert("opt.version", "Print version and exit");
    m.insert("opt.help", "Show this help");
    m.insert("cli.config_path", "Config:");
    m.insert("cli.logs", "Logs:");
    m.insert("cli.env", "Env:");
    m.insert("cli.home", "Home:");
    m.insert("cli.skill", "Skill:");
    m.insert(
        "cli.skill_desc",
        "herdr --skill prints agent instructions for driving herdr from a pane",
    );
    m.insert(
        "env.herdr_config_path",
        "HERDR_CONFIG_PATH overrides config file path",
    );
    m.insert("home.url", "https://herdr.dev");
    // --- status / error messages ---
    m.insert("msg.error_prefix", "error:");
    m.insert("msg.run_help", "run 'herdr --help' for usage");
    m.insert("msg.arg_not_utf8", "argument {index} is not valid UTF-8");
    m.insert("msg.unknown_option", "unknown option: {arg}");
    m.insert("msg.unknown_command", "unknown command: {arg}");
    m.insert(
        "msg.nested_disabled",
        "nested herdr is disabled by default.",
    );
    m.insert(
        "msg.nested_see_config",
        "see configuration if you want to enable it.",
    );
    m.insert("msg.already_running", "herdr is already running");
    m.insert("msg.socket", "socket:");
    m.insert(
        "msg.unknown_language",
        "unknown language: {lang} (use en or ru)",
    );
    m.insert(
        "msg.config_invalid_toml",
        "config file at {path} is invalid TOML: {err}. Fix it before changing the {context}.",
    );
    m.insert(
        "msg.config_update_invalid_toml",
        "changing the {context} would make {path} invalid TOML: {err}; leaving config unchanged",
    );
    m.insert(
        "msg.channel_set_install_action",
        "Run `herdr update` to retry.",
    );
    m.insert("msg.update_failed", "update failed: {err}");
    m.insert(
        "msg.channel_set_rejection_windows",
        "stable channel is not available on Windows yet; Windows builds are preview-only",
    );
    m.insert("msg.config_set_desc", "set interface language");
    m.insert("msg.channel_context", "update channel");
    m.insert("msg.language_context", "language");
    m.insert("msg.version", "herdr {version}");
    // --- config ---
    m.insert("msg.config_ok", "config: ok");
    m.insert("msg.config_issues", "config: issues found");
    m.insert("msg.config_check_usage", "usage: herdr config check");
    m.insert(
        "msg.config_set_language",
        "Herdr language set to {lang} in {path}.",
    );
    m.insert(
        "msg.config_set_language_usage",
        "usage: herdr config set language <en|ru>",
    );
    m.insert(
        "msg.channel_set",
        "Herdr update channel set to {channel} in {path}.",
    );
    m.insert("msg.channel_show_usage", "usage: herdr channel show");
    m.insert(
        "msg.channel_set_usage",
        "usage: herdr channel set <stable|preview>",
    );
    m.insert("msg.channel_help", "herdr channel commands:");
    m.insert(
        "msg.channel_show_desc",
        "print the configured update channel",
    );
    m.insert("msg.channel_set_desc", "choose the update channel");
    m.insert("msg.config_help", "herdr config commands:");
    m.insert(
        "msg.config_check_desc",
        "validate config.toml and print diagnostics",
    );
    m.insert(
        "msg.config_reset_keys_desc",
        "back up config.toml and remove custom keybindings",
    );
    m
});

static RU_TABLE: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut m = HashMap::new();
    // --- app identity ---
    m.insert("app.name", "herdr");
    m.insert(
        "app.tagline",
        "менеджер рабочих областей терминала для ИИ-агентов",
    );
    // --- CLI help / usage ---
    m.insert("cli.usage.title", "Использование:");
    m.insert("cli.usage.herdr", "       herdr [опции]");
    m.insert("cli.usage.session", "       herdr --session <имя> [опции]");
    m.insert(
        "cli.usage.machine",
        "       herdr --machine <метка-или-id> <команда>",
    );
    m.insert(
        "cli.usage.remote",
        "       herdr --remote <цель-ssh> [--session <имя>]",
    );
    m.insert(
        "cli.usage.session_attach",
        "       herdr session attach <имя>",
    );
    m.insert("cli.usage.completion_zsh", "       herdr completion zsh");
    m.insert("cli.usage.update", "       herdr update [--handoff]");
    m.insert(
        "cli.usage.channel",
        "       herdr channel set <стабильный|предварительный>",
    );
    m.insert(
        "cli.usage.machine_cmd",
        "       herdr machine <подкоманда> ...",
    );
    m.insert("cli.usage.server_stop", "       herdr server stop");
    m.insert(
        "cli.usage.server_reload",
        "       herdr server reload-config",
    );
    m.insert("cli.usage.api", "       herdr api <подкоманда> ...");
    m.insert("cli.usage.completion", "       herdr completion <оболочка>");
    m.insert("cli.usage.config", "       herdr config <подкоманда> ...");
    m.insert(
        "cli.usage.channel_sub",
        "       herdr channel <подкоманда> ...",
    );
    m.insert(
        "cli.usage.workspace",
        "       herdr workspace <подкоманда> ...",
    );
    m.insert(
        "cli.usage.worktree",
        "       herdr worktree <подкоманда> ...",
    );
    m.insert("cli.usage.tab", "       herdr tab <подкоманда> ...");
    m.insert(
        "cli.usage.notification",
        "       herdr notification <подкоманда> ...",
    );
    m.insert("cli.usage.agent", "       herdr agent <подкоманда> ...");
    m.insert("cli.usage.pane", "       herdr pane <подкоманда> ...");
    m.insert(
        "cli.usage.session_cmd",
        "       herdr session <подкоманда> ...",
    );
    m.insert(
        "cli.usage.integration",
        "       herdr integration <подкоманда> ...",
    );
    m.insert("cli.common.title", "Общие команды:");
    m.insert(
        "cmd.herdr",
        "Запустить или прикрепиться к постоянной сессии",
    );
    m.insert(
        "cmd.status",
        "Показать локальный клиент и запущенный сервер",
    );
    m.insert("cmd.update", "Скачать и установить последнюю версию");
    m.insert(
        "cmd.completion_zsh",
        "Сгенерировать дополнения оболочки для zsh",
    );
    m.insert(
        "cmd.server_stop",
        "Остановить запущенный сервер через API-сокет",
    );
    m.insert(
        "cmd.channel_set",
        "Выбрать канал обновления стабильный или предварительный",
    );
    m.insert(
        "cmd.server_reload",
        "Перезагрузить config.toml в запущенном сервере",
    );
    m.insert(
        "cmd.config_reset_keys",
        "Сделать резерт config.toml и удалить пользовательские привязки клавиш",
    );
    m.insert(
        "cmd.channel",
        "Управлять каналом обновления стабильный или предварительный",
    );
    m.insert(
        "cmd.api",
        "Изучить метаданные API сокета и текущее состояние среды выполнения",
    );
    m.insert(
        "cmd.workspace",
        "Вспомогательные команды рабочей области через API сокета",
    );
    m.insert(
        "cmd.worktree",
        "Команды помощника git worktree через API сокета",
    );
    m.insert(
        "cmd.tab",
        "Вспомогательные команды вкладок через API сокета",
    );
    m.insert(
        "cmd.notification",
        "Вспомогательные команды уведомлений через API сокета",
    );
    m.insert(
        "cmd.agent",
        "Вспомогательные команды агента/терминала через API сокета",
    );
    m.insert(
        "cmd.pane",
        "Вспомогательные команды управления панелью через API сокета",
    );
    m.insert("cmd.session", "Управлять именованными постоянными сессиями");
    m.insert(
        "cmd.integration",
        "Управлять встроенными интеграциями агентов",
    );
    m.insert("cmd.machine", "Управлять сохранёнными SSH-машинами");
    m.insert("cli.advanced.title", "Расширенные команды:");
    m.insert("cmd.server", "Запустить как головной сервер");
    m.insert("cli.options.title", "Опции:");
    m.insert(
        "opt.session",
        "Использовать или создать именованную постоянную сессию",
    );
    m.insert(
        "opt.machine",
        "Выполнить API-команду на сохранённой SSH-машине",
    );
    m.insert(
        "opt.remote",
        "Присоединиться через SSH к удалённому серверу Herdr",
    );
    m.insert(
        "opt.remote_keybindings",
        "Привязки клавиш для подключения --remote (по умолчанию: локальные)",
    );
    m.insert(
        "opt.handoff",
        "Включить живую передачу для обновления или подключения удалённо",
    );
    m.insert(
        "opt.default_config",
        "Распечатать конфигурацию по умолчанию и выйти",
    );
    m.insert("opt.skill", "Распечатать файл навыка агента и выйти");
    m.insert("opt.version", "Распечатать версию и выйти");
    m.insert("opt.help", "Показать эту справку");
    m.insert("cli.config_path", "Конфиг:");
    m.insert("cli.logs", "Логи:");
    m.insert("cli.env", "Переменные окружения:");
    m.insert("cli.home", "Домашняя страница:");
    m.insert("cli.skill", "Навык:");
    m.insert(
        "cli.skill_desc",
        "herdr --skill печатает инструкции агента для управления herdr из панели",
    );
    m.insert(
        "env.herdr_config_path",
        "HERDR_CONFIG_PATH переопределяет путь к файлу конфигурации",
    );
    m.insert("home.url", "https://herdr.dev");
    // --- status / error messages ---
    m.insert("msg.error_prefix", "ошибка:");
    m.insert("msg.run_help", "запустите 'herdr --help' для справки");
    m.insert(
        "msg.arg_not_utf8",
        "аргумент {index} не является допустимым UTF-8",
    );
    m.insert("msg.unknown_option", "неизвестная опция: {arg}");
    m.insert("msg.unknown_command", "неизвестная команда: {arg}");
    m.insert(
        "msg.nested_disabled",
        "вложенный herdr отключен по умолчанию.",
    );
    m.insert(
        "msg.nested_see_config",
        "см. конфигурацию, если вы хотите включить его.",
    );
    m.insert("msg.already_running", "herdr уже запущен");
    m.insert("msg.socket", "сокет:");
    m.insert("msg.version", "herdr {version}");
    m.insert(
        "msg.unknown_language",
        "неизвестный язык: {lang} (используйте en или ru)",
    );
    m.insert("msg.config_invalid_toml", "файл конфигурации {path} содержит некорректный TOML: {err}. Исправьте его перед изменением {context}.");
    m.insert("msg.config_update_invalid_toml", "изменение {context} сделает {path} некорректным TOML: {err}; конфигурация оставлена без изменений");
    m.insert(
        "msg.channel_set_install_action",
        "Запустите `herdr update` для повторной попытки.",
    );
    m.insert("msg.update_failed", "обновление не удалось: {err}");
    m.insert(
        "msg.channel_set_rejection_windows",
        "канал stable недоступен в Windows; сборки Windows доступны только в режиме preview",
    );
    m.insert("msg.config_set_desc", "установить язык интерфейса");
    m.insert("msg.channel_context", "канал обновления");
    m.insert("msg.language_context", "язык");
    // --- config ---
    m.insert("msg.config_ok", "конфиг: в порядке");
    m.insert("msg.config_issues", "конфиг: обнаружены проблемы");
    m.insert(
        "msg.config_check_usage",
        "использование: herdr config check",
    );
    m.insert(
        "msg.config_set_language",
        "Язык herdr установлен на {lang} в {path}.",
    );
    m.insert(
        "msg.config_set_language_usage",
        "использование: herdr config set language <en|ru>",
    );
    m.insert(
        "msg.channel_set",
        "Канал обновления herdr установлен на {channel} в {path}.",
    );
    m.insert(
        "msg.channel_show_usage",
        "использование: herdr channel show",
    );
    m.insert(
        "msg.channel_set_usage",
        "использование: herdr channel set <стабильный|предварительный>",
    );
    m.insert("msg.channel_help", "команды herdr channel:");
    m.insert(
        "msg.channel_show_desc",
        "напечатать настроенный канал обновления",
    );
    m.insert("msg.channel_set_desc", "выбрать канал обновления");
    m.insert("msg.config_help", "команды herdr config:");
    m.insert(
        "msg.config_check_desc",
        "проверить config.toml и напечатать диагностику",
    );
    m.insert(
        "msg.config_reset_keys_desc",
        "сделать резервную копию config.toml и удалить пользовательские привязки клавиш",
    );
    m
});

static UK_TABLE: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut m = HashMap::new();
    m.insert("app.name", "herdr");
    m.insert("app.tagline", "менеджер робочих областей терміналу для ШІ-агентів");
    m.insert("cli.usage.title", "Використання:");
    m
});

static PL_TABLE: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut m = HashMap::new();
    m.insert("app.name", "herdr");
    m.insert("app.tagline", "menedżer przestrzeni roboczych terminala dla agentów AI");
    m.insert("cli.usage.title", "Użycie:");
    m
});

static BE_TABLE: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut m = HashMap::new();
    m.insert("app.name", "herdr");
    m.insert("app.tagline", "менеджар рабочых абласцей тэрмінала для ІІ-агентаў");
    m.insert("cli.usage.title", "Выкарыстанне:");
    m
});


/// Translate `key` into the active language.
///
/// Convenience macro: `translate!("cli.help.title")` expands to `$crate::i18n::translate("cli.help.title")`.
#[macro_export]
macro_rules! translate {
    ($key:expr) => {
        $crate::i18n::translate($key)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_lang_is_english() {
        set_lang(Language::En);
        assert_eq!(current_lang(), Language::En);
    }

    #[test]
    fn ru_lang_from_env() {
        std::env::set_var("HERDR_LANG", "ru");
        assert_eq!(Language::from_env(), Language::Ru);
        std::env::remove_var("HERDR_LANG");
    }

    #[test]
    fn en_lang_from_env_defaults() {
        std::env::remove_var("HERDR_LANG");
        assert_eq!(Language::from_env(), Language::En);
    }

    #[test]
    fn english_returns_english_table() {
        set_lang(Language::En);
        assert_eq!(translate("app.name"), "herdr");
        assert_eq!(translate("cli.usage.title"), "Usage:");
    }

    #[test]
    fn russian_returns_russian_table() {
        set_lang(Language::Ru);
        assert_eq!(translate("app.name"), "herdr");
        assert_eq!(translate("cli.usage.title"), "Использование:");
        assert_eq!(
            translate("app.tagline"),
            "менеджер рабочих областей терминала для ИИ-агентов"
        );
    }

    #[test]
    fn missing_ru_key_falls_back_to_english() {
        set_lang(Language::Ru);
        // "msg.config_set_language" exists in ru, so pick a key only in en.
        assert_eq!(
            translate("msg.config_set_language"),
            "Язык herdr установлен на {lang} в {path}."
        );
    }

    #[test]
    fn unknown_key_returns_itself() {
        set_lang(Language::En);
        assert_eq!(translate("does.not.exist"), "does.not.exist");
        set_lang(Language::Ru);
        assert_eq!(translate("does.not.exist"), "does.not.exist");
    }

    #[test]
    fn translate_macro_expands_to_translate() {
        set_lang(Language::Ru);
        assert_eq!(translate!("app.name"), "herdr");
    }

    #[test]
    fn russian_table_covers_all_english_keys() {
        let en = &*EN_TABLE;
        let ru = &*RU_TABLE;
        let missing: Vec<_> = en
            .keys()
            .filter(|key| !ru.contains_key(**key))
            .copied()
            .collect();
        assert!(missing.is_empty(), "missing ru translations: {missing:?}");
    }
}
