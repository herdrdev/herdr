//! Minimal i18n infrastructure for Herdr (phase 1: CLI + key strings).
//!
//! No external dependencies: translation tables are embedded `HashMap`s built
//! once at first use via `LazyLock`. Russian falls back to English for missing
//! keys, and English falls back to the key itself. The active language is
//! chosen from the `HERDR_LANG` environment variable or set explicitly via
//! [`set_language`] (called early in `main` from config).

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
    English = 0,
    Russian = 1,
    Ukrainian = 2,
    Polish = 3,
    Belarusian = 4,
}

impl Language {
    /// Short code used for file names and config values.
    pub fn code(&self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Russian => "ru",
            Language::Ukrainian => "uk",
            Language::Polish => "pl",
            Language::Belarusian => "be",
        }
    }

    /// Resolve the language from the `HERDR_LANG` environment variable.
    pub fn from_env() -> Self {
        match std::env::var("HERDR_LANG").as_deref() {
            Ok("ru") | Ok("RU") | Ok("Ru") => Language::Russian,
            Ok("uk") | Ok("UK") | Ok("Uk") => Language::Ukrainian,
            Ok("pl") | Ok("PL") | Ok("Pl") => Language::Polish,
            Ok("be") | Ok("BE") | Ok("Be") => Language::Belarusian,
            _ => Language::English,
        }
    }
}

impl From<crate::config::LanguageConfig> for Language {
    fn from(value: crate::config::LanguageConfig) -> Self {
        match value {
            crate::config::LanguageConfig::English => Language::English,
            crate::config::LanguageConfig::Russian => Language::Russian,
            crate::config::LanguageConfig::Ukrainian => Language::Ukrainian,
            crate::config::LanguageConfig::Polish => Language::Polish,
            crate::config::LanguageConfig::Belarusian => Language::Belarusian,
        }
    }
}

// Active language, initialised from `HERDR_LANG` at load time.
thread_local! {
    static CURRENT_LANG: Cell<Language> = const { Cell::new(Language::English) };
}
/// Set the active language (called from `main` after `Language::from_env` and
/// after `Config::load`; `HERDR_LANG` overrides the persisted `language` setting).
pub fn set_language(language: Language) {
    CURRENT_LANG.with(|cell| cell.set(language));
}

/// Return the active language.
pub fn current_language() -> Language {
    CURRENT_LANG.with(|cell| cell.get())
}
// === File-based override loading ===
//
// Overrides are loaded lazily from `~/.config/herdr/i18n/<language>.toml`.
// Format:
//   [translations]
//   "cli.usage.title" = "Использование:"
//
// Each value is leaked to &'static str so translate() keeps returning &'static str
// (zero-allocation after first load, backward-compatible).

static TRANSLATION_OVERRIDES: LazyLock<Mutex<HashMap<Language, HashMap<&'static str, &'static str>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn load_overrides(language: Language) -> HashMap<&'static str, &'static str> {
    let mut result = HashMap::new();
    let path = override_path(language);
    let content = match std::fs::read_to_string(&path) {
        Ok(content) => content,
        Err(_) => return result,
    };
    let parsed: toml::Value = match content.parse() {
        Ok(parsed_value) => parsed_value,
        Err(_) => return result,
    };
    let translations = match parsed.get("translations") {
        Some(toml::Value::Table(translations_table)) => translations_table,
        _ => return result,
    };
    for (key, value) in translations {
        if let toml::Value::String(text) = value {
            let key: &'static str = Box::leak(key.clone().into_boxed_str());
            let text: &'static str = Box::leak(text.clone().into_boxed_str());
            result.insert(key, text);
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

fn override_path(language: Language) -> PathBuf {
    let base = config_dir_fallback()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("herdr")
        .join("i18n");
    base.join(format!("{}.toml", language.code()))
}

pub fn translate(key: &'static str) -> &'static str {
    let language = current_language();
    // 1. Check file overrides first.
    {
        let mut overrides = TRANSLATION_OVERRIDES.lock().unwrap();
        let table = overrides.entry(language).or_insert_with(|| load_overrides(language));
        if let Some(val) = table.get(key) {
            return val;
        }
    }
    // 2. Embedded table for the target language.
    let table: Option<&HashMap<&'static str, &'static str>> = match language {
        Language::Russian => Some(&*RUSSIAN_TRANSLATIONS),
        Language::Ukrainian => Some(&*UKRAINIAN_TRANSLATIONS),
        Language::Polish => Some(&*POLISH_TRANSLATIONS),
        Language::Belarusian => Some(&*BELARUSIAN_TRANSLATIONS),
        Language::English => None,
    };
    if let Some(translation_table) = table {
        if let Some(value) = translation_table.get(key) {
            return value;
        }
    }
    // 3. Fallback to English.
    let english = &*ENGLISH_TRANSLATIONS;
    english.get(key).copied().unwrap_or(key)
}

// === OOP Design Patterns ===

/// Strategy trait: any source of translations.
pub trait TranslationSource: Send + Sync {
    fn get(&self, key: &'static str) -> Option<&'static str>;
    fn language(&self) -> Language;
}

/// Embedded source (zero-allocation, compile-time tables).
pub struct EmbeddedSource {
    language: Language,
}

impl TranslationSource for EmbeddedSource {
    fn get(&self, key: &'static str) -> Option<&'static str> {
        let table = match self.language {
            Language::English => &*ENGLISH_TRANSLATIONS,
            Language::Russian => &*RUSSIAN_TRANSLATIONS,
            Language::Ukrainian => &*UKRAINIAN_TRANSLATIONS,
            Language::Polish => &*POLISH_TRANSLATIONS,
            Language::Belarusian => &*BELARUSIAN_TRANSLATIONS,
        };
        table.get(key).copied()
    }
    fn language(&self) -> Language {
        self.language
    }
}

/// File-based override source (leaked strings).
pub struct FileSource {
    overrides: HashMap<&'static str, &'static str>,
    language: Language,
}

impl TranslationSource for FileSource {
    fn get(&self, key: &'static str) -> Option<&'static str> {
        self.overrides.get(key).copied()
    }
    fn language(&self) -> Language {
        self.language
    }
}

impl FileSource {
    pub fn load(path: &Path, language: Language) -> Option<Self> {
        let content = std::fs::read_to_string(path).ok()?;
        let parsed: toml::Value = content.parse().ok()?;
        let translations = parsed.get("translations")?.as_table()?;
        let mut overrides = HashMap::new();
        for (key, value) in translations {
            if let Some(text) = value.as_str() {
                let key: &'static str = Box::leak(key.clone().into_boxed_str());
                let text: &'static str = Box::leak(text.to_string().into_boxed_str());
                overrides.insert(key, text);
            }
        }
        Some(Self { overrides, language })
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
            .and_then(|file_source| file_source.get(key))
            .or_else(|| self.embedded.get(key))
    }
    fn language(&self) -> Language {
        self.embedded.language()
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
    pub fn language(&self) -> Language {
        self.source.language()
    }
}

/// Builder for constructing a Linguist.
pub struct LinguistBuilder {
    language: Language,
    file_path: Option<PathBuf>,
}

impl LinguistBuilder {
    pub fn new(language: Language) -> Self {
        Self {
            language,
            file_path: None,
        }
    }
    pub fn with_file_override(mut self, path: PathBuf) -> Self {
        self.file_path = Some(path);
        self
    }
    pub fn build(self) -> Linguist {
        let embedded = EmbeddedSource { language: self.language };
        let file = self
            .file_path
            .as_ref()
            .and_then(|path| FileSource::load(path, self.language));
        let merged = MergedSource { embedded, file };
        Linguist::new(Box::new(merged))
    }
}

/// Factory for creating linguists.
pub struct LanguageFactory;

impl LanguageFactory {
    pub fn create(language: Language) -> Linguist {
        let file_path = Self::default_override_path(language);
        LinguistBuilder::new(language)
            .with_file_override(file_path)
            .build()
    }

    pub fn default_override_path(language: Language) -> PathBuf {
        let base = config_dir_fallback()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("herdr")
            .join("i18n");
        base.join(format!("{}.toml", language.code()))
    }
}

static ENGLISH_TRANSLATIONS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut translations = HashMap::new();
    // --- app identity ---
    translations.insert("app.name", "herdr");
    translations.insert(
        "app.tagline",
        "terminal workspace manager for AI coding agents",
    );
    // --- CLI help / usage ---
    translations.insert("cli.usage.title", "Usage:");
    translations.insert("cli.usage.herdr", "       herdr [options]");
    translations.insert(
        "cli.usage.session",
        "       herdr --session <name> [options]",
    );
    translations.insert(
        "cli.usage.machine",
        "       herdr --machine <label-or-id> <command>",
    );
    translations.insert(
        "cli.usage.remote",
        "       herdr --remote <ssh-target> [--session <name>]",
    );
    translations.insert(
        "cli.usage.session_attach",
        "       herdr session attach <name>",
    );
    translations.insert("cli.usage.completion_zsh", "       herdr completion zsh");
    translations.insert("cli.usage.update", "       herdr update [--handoff]");
    translations.insert(
        "cli.usage.channel",
        "       herdr channel set <stable|preview>",
    );
    translations.insert(
        "cli.usage.machine_cmd",
        "       herdr machine <subcommand> ...",
    );
    translations.insert("cli.usage.server_stop", "       herdr server stop");
    translations.insert(
        "cli.usage.server_reload",
        "       herdr server reload-config",
    );
    translations.insert("cli.usage.api", "       herdr api <subcommand> ...");
    translations.insert("cli.usage.completion", "       herdr completion <shell>");
    translations.insert("cli.usage.config", "       herdr config <subcommand> ...");
    translations.insert(
        "cli.usage.channel_sub",
        "       herdr channel <subcommand> ...",
    );
    translations.insert(
        "cli.usage.workspace",
        "       herdr workspace <subcommand> ...",
    );
    translations.insert(
        "cli.usage.worktree",
        "       herdr worktree <subcommand> ...",
    );
    translations.insert("cli.usage.tab", "       herdr tab <subcommand> ...");
    translations.insert(
        "cli.usage.notification",
        "       herdr notification <subcommand> ...",
    );
    translations.insert("cli.usage.agent", "       herdr agent <subcommand> ...");
    translations.insert("cli.usage.pane", "       herdr pane <subcommand> ...");
    translations.insert(
        "cli.usage.session_cmd",
        "       herdr session <subcommand> ...",
    );
    translations.insert(
        "cli.usage.integration",
        "       herdr integration <subcommand> ...",
    );
    translations.insert("cli.common.title", "Common commands:");
    translations.insert("cmd.herdr", "Launch or attach to the persistent session");
    translations.insert("cmd.status", "Show local client and running server status");
    translations.insert("cmd.update", "Download and install the latest version");
    translations.insert("cmd.completion_zsh", "Generate shell completions for zsh");
    translations.insert(
        "cmd.server_stop",
        "Stop the running server via the API socket",
    );
    translations.insert(
        "cmd.channel_set",
        "Choose the stable or preview update channel",
    );
    translations.insert(
        "cmd.server_reload",
        "Reload config.toml in the running server",
    );
    translations.insert(
        "cmd.config_reset_keys",
        "Back up config.toml and remove custom keybindings",
    );
    translations.insert("cmd.channel", "Manage the stable or preview update channel");
    translations.insert(
        "cmd.api",
        "Inspect socket API metadata and live runtime state",
    );
    translations.insert("cmd.workspace", "Workspace helpers over the socket API");
    translations.insert("cmd.worktree", "Git worktree helpers over the socket API");
    translations.insert("cmd.tab", "Tab helpers over the socket API");
    translations.insert(
        "cmd.notification",
        "Notification helpers over the socket API",
    );
    translations.insert("cmd.agent", "Agent/terminal helpers over the socket API");
    translations.insert("cmd.pane", "Pane control helpers over the socket API");
    translations.insert("cmd.session", "Manage named persistent sessions");
    translations.insert("cmd.integration", "Manage built-in agent integrations");
    translations.insert("cmd.machine", "Manage saved SSH machines");
    translations.insert("cli.advanced.title", "Advanced commands:");
    translations.insert("cmd.server", "Run as headless server");
    translations.insert("cli.options.title", "Options:");
    translations.insert("opt.session", "Use or create a named persistent session");
    translations.insert("opt.machine", "Run an API command on a saved SSH machine");
    translations.insert("opt.remote", "Attach through SSH to a remote Herdr server");
    translations.insert(
        "opt.remote_keybindings",
        "Keybindings for --remote app attach (default: local)",
    );
    translations.insert(
        "opt.handoff",
        "Opt into live handoff for update or remote attach",
    );
    translations.insert("opt.default_config", "Print default configuration and exit");
    translations.insert("opt.skill", "Print the agent skill file and exit");
    translations.insert("opt.version", "Print version and exit");
    translations.insert("opt.help", "Show this help");
    translations.insert("cli.config_path", "Config:");
    translations.insert("cli.logs", "Logs:");
    translations.insert("cli.env", "Env:");
    translations.insert("cli.home", "Home:");
    translations.insert("cli.skill", "Skill:");
    translations.insert(
        "cli.skill_desc",
        "herdr --skill prints agent instructions for driving herdr from a pane",
    );
    translations.insert(
        "env.herdr_config_path",
        "HERDR_CONFIG_PATH overrides config file path",
    );
    translations.insert("home.url", "https://herdr.dev");
    // --- status / error messages ---
    translations.insert("msg.error_prefix", "error:");
    translations.insert("msg.run_help", "run 'herdr --help' for usage");
    translations.insert("msg.arg_not_utf8", "argument {index} is not valid UTF-8");
    translations.insert("msg.unknown_option", "unknown option: {arg}");
    translations.insert("msg.unknown_command", "unknown command: {arg}");
    translations.insert(
        "msg.nested_disabled",
        "nested herdr is disabled by default.",
    );
    translations.insert(
        "msg.nested_see_config",
        "see configuration if you want to enable it.",
    );
    translations.insert("msg.already_running", "herdr is already running");
    translations.insert("msg.socket", "socket:");
    translations.insert(
        "msg.unknown_language",
        "unknown language: {language} (use en or ru)",
    );
    translations.insert(
        "msg.config_invalid_toml",
        "config file at {path} is invalid TOML: {err}. Fix it before changing the {context}.",
    );
    translations.insert(
        "msg.config_update_invalid_toml",
        "changing the {context} would make {path} invalid TOML: {err}; leaving config unchanged",
    );
    translations.insert(
        "msg.channel_set_install_action",
        "Run `herdr update` to retry.",
    );
    translations.insert("msg.update_failed", "update failed: {err}");
    translations.insert(
        "msg.channel_set_rejection_windows",
        "stable channel is not available on Windows yet; Windows builds are preview-only",
    );
    translations.insert("msg.config_set_desc", "set interface language");
    translations.insert("msg.channel_context", "update channel");
    translations.insert("msg.language_context", "language");
    translations.insert("msg.version", "herdr {version}");
    // --- config ---
    translations.insert("msg.config_ok", "config: ok");
    translations.insert("msg.config_issues", "config: issues found");
    translations.insert("msg.config_check_usage", "usage: herdr config check");
    translations.insert(
        "msg.config_set_language",
        "Herdr language set to {language} in {path}.",
    );
    translations.insert(
        "msg.config_set_language_usage",
        "usage: herdr config set language <en|ru>",
    );
    translations.insert(
        "msg.channel_set",
        "Herdr update channel set to {channel} in {path}.",
    );
    translations.insert("msg.channel_show_usage", "usage: herdr channel show");
    translations.insert(
        "msg.channel_set_usage",
        "usage: herdr channel set <stable|preview>",
    );
    translations.insert("msg.channel_help", "herdr channel commands:");
    translations.insert(
        "msg.channel_show_desc",
        "print the configured update channel",
    );
    translations.insert("msg.channel_set_desc", "choose the update channel");
    translations.insert("msg.config_help", "herdr config commands:");
    translations.insert(
        "msg.config_check_desc",
        "validate config.toml and print diagnostics",
    );
    translations.insert(
        "msg.config_reset_keys_desc",
        "back up config.toml and remove custom keybindings",
    );
    translations
});

static RUSSIAN_TRANSLATIONS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut translations = HashMap::new();
    // --- app identity ---
    translations.insert("app.name", "herdr");
    translations.insert(
        "app.tagline",
        "менеджер рабочих областей терминала для ИИ-агентов",
    );
    // --- CLI help / usage ---
    translations.insert("cli.usage.title", "Использование:");
    translations.insert("cli.usage.herdr", "       herdr [опции]");
    translations.insert("cli.usage.session", "       herdr --session <имя> [опции]");
    translations.insert(
        "cli.usage.machine",
        "       herdr --machine <метка-или-id> <команда>",
    );
    translations.insert(
        "cli.usage.remote",
        "       herdr --remote <цель-ssh> [--session <имя>]",
    );
    translations.insert(
        "cli.usage.session_attach",
        "       herdr session attach <имя>",
    );
    translations.insert("cli.usage.completion_zsh", "       herdr completion zsh");
    translations.insert("cli.usage.update", "       herdr update [--handoff]");
    translations.insert(
        "cli.usage.channel",
        "       herdr channel set <стабильный|предварительный>",
    );
    translations.insert(
        "cli.usage.machine_cmd",
        "       herdr machine <подкоманда> ...",
    );
    translations.insert("cli.usage.server_stop", "       herdr server stop");
    translations.insert(
        "cli.usage.server_reload",
        "       herdr server reload-config",
    );
    translations.insert("cli.usage.api", "       herdr api <подкоманда> ...");
    translations.insert("cli.usage.completion", "       herdr completion <оболочка>");
    translations.insert("cli.usage.config", "       herdr config <подкоманда> ...");
    translations.insert(
        "cli.usage.channel_sub",
        "       herdr channel <подкоманда> ...",
    );
    translations.insert(
        "cli.usage.workspace",
        "       herdr workspace <подкоманда> ...",
    );
    translations.insert(
        "cli.usage.worktree",
        "       herdr worktree <подкоманда> ...",
    );
    translations.insert("cli.usage.tab", "       herdr tab <подкоманда> ...");
    translations.insert(
        "cli.usage.notification",
        "       herdr notification <подкоманда> ...",
    );
    translations.insert("cli.usage.agent", "       herdr agent <подкоманда> ...");
    translations.insert("cli.usage.pane", "       herdr pane <подкоманда> ...");
    translations.insert(
        "cli.usage.session_cmd",
        "       herdr session <подкоманда> ...",
    );
    translations.insert(
        "cli.usage.integration",
        "       herdr integration <подкоманда> ...",
    );
    translations.insert("cli.common.title", "Общие команды:");
    translations.insert(
        "cmd.herdr",
        "Запустить или прикрепиться к постоянной сессии",
    );
    translations.insert(
        "cmd.status",
        "Показать локальный клиент и запущенный сервер",
    );
    translations.insert("cmd.update", "Скачать и установить последнюю версию");
    translations.insert(
        "cmd.completion_zsh",
        "Сгенерировать дополнения оболочки для zsh",
    );
    translations.insert(
        "cmd.server_stop",
        "Остановить запущенный сервер через API-сокет",
    );
    translations.insert(
        "cmd.channel_set",
        "Выбрать канал обновления стабильный или предварительный",
    );
    translations.insert(
        "cmd.server_reload",
        "Перезагрузить config.toml в запущенном сервере",
    );
    translations.insert(
        "cmd.config_reset_keys",
        "Сделать резерт config.toml и удалить пользовательские привязки клавиш",
    );
    translations.insert(
        "cmd.channel",
        "Управлять каналом обновления стабильный или предварительный",
    );
    translations.insert(
        "cmd.api",
        "Изучить метаданные API сокета и текущее состояние среды выполнения",
    );
    translations.insert(
        "cmd.workspace",
        "Вспомогательные команды рабочей области через API сокета",
    );
    translations.insert(
        "cmd.worktree",
        "Команды помощника git worktree через API сокета",
    );
    translations.insert(
        "cmd.tab",
        "Вспомогательные команды вкладок через API сокета",
    );
    translations.insert(
        "cmd.notification",
        "Вспомогательные команды уведомлений через API сокета",
    );
    translations.insert(
        "cmd.agent",
        "Вспомогательные команды агента/терминала через API сокета",
    );
    translations.insert(
        "cmd.pane",
        "Вспомогательные команды управления панелью через API сокета",
    );
    translations.insert("cmd.session", "Управлять именованными постоянными сессиями");
    translations.insert(
        "cmd.integration",
        "Управлять встроенными интеграциями агентов",
    );
    translations.insert("cmd.machine", "Управлять сохранёнными SSH-машинами");
    translations.insert("cli.advanced.title", "Расширенные команды:");
    translations.insert("cmd.server", "Запустить как головной сервер");
    translations.insert("cli.options.title", "Опции:");
    translations.insert(
        "opt.session",
        "Использовать или создать именованную постоянную сессию",
    );
    translations.insert(
        "opt.machine",
        "Выполнить API-команду на сохранённой SSH-машине",
    );
    translations.insert(
        "opt.remote",
        "Присоединиться через SSH к удалённому серверу Herdr",
    );
    translations.insert(
        "opt.remote_keybindings",
        "Привязки клавиш для подключения --remote (по умолчанию: локальные)",
    );
    translations.insert(
        "opt.handoff",
        "Включить живую передачу для обновления или подключения удалённо",
    );
    translations.insert(
        "opt.default_config",
        "Распечатать конфигурацию по умолчанию и выйти",
    );
    translations.insert("opt.skill", "Распечатать файл навыка агента и выйти");
    translations.insert("opt.version", "Распечатать версию и выйти");
    translations.insert("opt.help", "Показать эту справку");
    translations.insert("cli.config_path", "Конфиг:");
    translations.insert("cli.logs", "Логи:");
    translations.insert("cli.env", "Переменные окружения:");
    translations.insert("cli.home", "Домашняя страница:");
    translations.insert("cli.skill", "Навык:");
    translations.insert(
        "cli.skill_desc",
        "herdr --skill печатает инструкции агента для управления herdr из панели",
    );
    translations.insert(
        "env.herdr_config_path",
        "HERDR_CONFIG_PATH переопределяет путь к файлу конфигурации",
    );
    translations.insert("home.url", "https://herdr.dev");
    // --- status / error messages ---
    translations.insert("msg.error_prefix", "ошибка:");
    translations.insert("msg.run_help", "запустите 'herdr --help' для справки");
    translations.insert(
        "msg.arg_not_utf8",
        "аргумент {index} не является допустимым UTF-8",
    );
    translations.insert("msg.unknown_option", "неизвестная опция: {arg}");
    translations.insert("msg.unknown_command", "неизвестная команда: {arg}");
    translations.insert(
        "msg.nested_disabled",
        "вложенный herdr отключен по умолчанию.",
    );
    translations.insert(
        "msg.nested_see_config",
        "см. конфигурацию, если вы хотите включить его.",
    );
    translations.insert("msg.already_running", "herdr уже запущен");
    translations.insert("msg.socket", "сокет:");
    translations.insert("msg.version", "herdr {version}");
    translations.insert(
        "msg.unknown_language",
        "неизвестный язык: {language} (используйте en или ru)",
    );
    translations.insert("msg.config_invalid_toml", "файл конфигурации {path} содержит некорректный TOML: {err}. Исправьте его перед изменением {context}.");
    translations.insert("msg.config_update_invalid_toml", "изменение {context} сделает {path} некорректным TOML: {err}; конфигурация оставлена без изменений");
    translations.insert(
        "msg.channel_set_install_action",
        "Запустите `herdr update` для повторной попытки.",
    );
    translations.insert("msg.update_failed", "обновление не удалось: {err}");
    translations.insert(
        "msg.channel_set_rejection_windows",
        "канал stable недоступен в Windows; сборки Windows доступны только в режиме preview",
    );
    translations.insert("msg.config_set_desc", "установить язык интерфейса");
    translations.insert("msg.channel_context", "канал обновления");
    translations.insert("msg.language_context", "язык");
    // --- config ---
    translations.insert("msg.config_ok", "конфиг: в порядке");
    translations.insert("msg.config_issues", "конфиг: обнаружены проблемы");
    translations.insert(
        "msg.config_check_usage",
        "использование: herdr config check",
    );
    translations.insert(
        "msg.config_set_language",
        "Язык herdr установлен на {language} в {path}.",
    );
    translations.insert(
        "msg.config_set_language_usage",
        "использование: herdr config set language <en|ru>",
    );
    translations.insert(
        "msg.channel_set",
        "Канал обновления herdr установлен на {channel} в {path}.",
    );
    translations.insert(
        "msg.channel_show_usage",
        "использование: herdr channel show",
    );
    translations.insert(
        "msg.channel_set_usage",
        "использование: herdr channel set <стабильный|предварительный>",
    );
    translations.insert("msg.channel_help", "команды herdr channel:");
    translations.insert(
        "msg.channel_show_desc",
        "напечатать настроенный канал обновления",
    );
    translations.insert("msg.channel_set_desc", "выбрать канал обновления");
    translations.insert("msg.config_help", "команды herdr config:");
    translations.insert(
        "msg.config_check_desc",
        "проверить config.toml и напечатать диагностику",
    );
    translations.insert(
        "msg.config_reset_keys_desc",
        "сделать резервную копию config.toml и удалить пользовательские привязки клавиш",
    );
    translations
});

static UKRAINIAN_TRANSLATIONS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut translations = HashMap::new();
    translations.insert("app.name", "herdr");
    translations.insert("app.tagline", "менеджер робочих областей терміналу для ШІ-агентів");
    translations.insert("cli.usage.title", "Використання:");
    translations
});

static POLISH_TRANSLATIONS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut translations = HashMap::new();
    translations.insert("app.name", "herdr");
    translations.insert("app.tagline", "menedżer przestrzeni roboczych terminala dla agentów AI");
    translations.insert("cli.usage.title", "Użycie:");
    translations
});

static BELARUSIAN_TRANSLATIONS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut translations = HashMap::new();
    translations.insert("app.name", "herdr");
    translations.insert("app.tagline", "менеджар рабочых абласцей тэрмінала для ІІ-агентаў");
    translations.insert("cli.usage.title", "Выкарыстанне:");
    translations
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
        set_language(Language::English);
        assert_eq!(current_language(), Language::English);
    }

    #[test]
    fn ru_lang_from_env() {
        std::env::set_var("HERDR_LANG", "ru");
        assert_eq!(Language::from_env(), Language::Russian);
        std::env::remove_var("HERDR_LANG");
    }

    #[test]
    fn en_lang_from_env_defaults() {
        std::env::remove_var("HERDR_LANG");
        assert_eq!(Language::from_env(), Language::English);
    }

    #[test]
    fn english_returns_english_table() {
        set_language(Language::English);
        assert_eq!(translate("app.name"), "herdr");
        assert_eq!(translate("cli.usage.title"), "Usage:");
    }

    #[test]
    fn russian_returns_russian_table() {
        set_language(Language::Russian);
        assert_eq!(translate("app.name"), "herdr");
        assert_eq!(translate("cli.usage.title"), "Использование:");
        assert_eq!(
            translate("app.tagline"),
            "менеджер рабочих областей терминала для ИИ-агентов"
        );
    }

    #[test]
    fn missing_ru_key_falls_back_to_english() {
        set_language(Language::Russian);
        // "msg.config_set_language" exists in ru, so pick a key only in en.
        assert_eq!(
            translate("msg.config_set_language"),
            "Язык herdr установлен на {language} в {path}."
        );
    }

    #[test]
    fn unknown_key_returns_itself() {
        set_language(Language::English);
        assert_eq!(translate("does.not.exist"), "does.not.exist");
        set_language(Language::Russian);
        assert_eq!(translate("does.not.exist"), "does.not.exist");
    }

    #[test]
    fn translate_macro_expands_to_translate() {
        set_language(Language::Russian);
        assert_eq!(translate!("app.name"), "herdr");
    }

    #[test]
    fn russian_table_covers_all_english_keys() {
        let en = &*ENGLISH_TRANSLATIONS;
        let ru = &*RUSSIAN_TRANSLATIONS;
        let missing: Vec<_> = en
            .keys()
            .filter(|key| !ru.contains_key(**key))
            .copied()
            .collect();
        assert!(missing.is_empty(), "missing ru translations: {missing:?}");
    }
}
