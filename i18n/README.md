# i18n

This directory contains Herdr interface translations.

- `translations.toml` is the embedded source of truth for UI strings.
- Optional runtime overrides live next to `config.toml` as `i18n/<lang>.toml`.
- English (`en`) is the fallback language and the reference for keys.

## How to add a new language

Example below uses `fr` (French). Replace it with your language tag.

### 1. Add the language metadata in code

Edit `src/i18n.rs`:

1. Add a new variant to `Language`:
   - `French` with `#[serde(rename = "fr")]`.
2. Add the same language to `Language::ALL` in display order.
3. Add one entry to `LANGUAGE_META` with:
   - `language: Language::French`
   - `code: "fr"`
   - `plural: PluralRule::...` (pick the rule that matches the language)
4. Add a matching `LINGUISTS` entry:
   - `LazyLock::new(|| LanguageFactory::create(Language::French))`
5. Add the `index()` match arm for the new variant (keep order aligned with `ALL`).

Keep `Language` variants, `ALL`, `index()`, `LANGUAGE_META`, and `LINGUISTS` in the same order.

### 2. Add translations

Edit `i18n/translations.toml`.

- Add `fr = "..."` to existing keys.
- English is required for every key. Other languages may be partial; missing keys fall back to English, then to the key itself.
- Keep placeholders unchanged (for example `{count}`, `{path}`, `{err}`).
- For count-dependent keys, use CLDR plural forms:

```toml
[translations."msg.example_count"]
en = { one = "{count} item", other = "{count} items" }
fr = { one = "{count} élément", other = "{count} éléments" }
```

The runtime picks the form using `PluralRule` for the language and falls back to `other`/`many`/`few`/`one` when a form is missing.

### 3. Update language-facing messages (if needed)

If the new language should be selectable from CLI/config help text, update:

- `src/cli.rs` (config help line is generated from `Language::ALL`, but keep text consistent if you touch it)
- `i18n/translations.toml` keys:
  - `msg.config_set_language_usage`
  - `msg.unknown_language`
- `docs/next/website/src/content/docs/configuration.mdx` (and localized docs if present) where the language list is shown.

### 4. Check

Run formatting and i18n tests:

```bash
cargo fmt --all
cargo test i18n
```

Recommended before pushing:

```bash
cargo clippy --all-targets -- -D warnings
```

## Runtime behavior (must keep)

- Embedded translations are compiled from `i18n/translations.toml`.
- Override file path: `<config dir>/i18n/<lang>.toml` (for example `~/.config/herdr/i18n/fr.toml`).
- Override format:

```toml
[translations]
"cli.usage.title" = "Usage (custom):"
```

- Lookup precedence: override file -> selected language embedded table -> English embedded table -> key.
- Language resolution precedence: `HERDR_LANG`, then `LC_ALL`, then `LC_MESSAGES`, then `LANG`, then config `language`, then default `en`.
- `herdr config set language <code>` accepts any language code from `Language::ALL`.

## Notes

This is intentionally a small, low-risk structure (not a fully data-driven language registry). Adding a language is mostly mechanical, but still requires touching the enum + metadata + linguist list in `src/i18n.rs`. A future refactor can reduce that further by deriving metadata from a single registry/macro.
