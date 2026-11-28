# Source-proven catalog lookups

A call becomes a literal only when the locale, the namespace, the key, and a JSON module inside the project are all closed constants, and the callee is a pure index chain over that module. A missing key, a dynamic import, a parameter, a session or request locale, or an interpolation argument stays opaque. The adapter does not invent fallback copy.

## Independent fixture

`messages.json` contains `empty: "Shelf is empty"`. `Shelf` indexes that module with the constants `en` and `notes`. `Runtime` receives `locale` as a prop. The parent passes the literal `"en"`, and that value stays a prop. It is not compiled into the string.

Boat Linux, Rust 1.100.1, `cargo test --locked -p dui-lang-typescript --test source_translation`: 32 passed, including `static_catalog_lookup_requires_locale_namespace_key_and_json_module`.

| Viewport | Compiled heading | Unresolved part | Capture |
| --- | --- | --- | --- |
| 1440×920 | Shelf is empty | `[t]` | [catalog-1440.png](catalog-1440.png) |
| 390×844 | Shelf is empty | `[t]` | [catalog-390.png](catalog-390.png) |

## Cal.com `/event-types`

Pinned source `ae027bb70e694e2d2c44569f398d6cbcee0389b1`, the same pin as the #452 and #496 measurements. Extracting `modules/event-types/views/event-types-listing-view.tsx` does not produce `Create your first event type`. `CreateFirstEventTypeView` keeps this headline:

```json
{
  "kind": "opaque",
  "text": "searchTerm ? t(\"no_result_found_for\", { searchTerm }) : t(\"new_event_type_heading\")"
}
```

`t` is `useLocale()`. The hook reads `AppRouterI18nContext`. The root layout sets `ns` to the literal `"common"` and loads messages with `loadTranslations(locale, ns)`. `locale` is `getLocale(headers, cookies)`. That function returns the session token's `locale` claim when present, otherwise the `Accept-Language` match. `loadTranslations` uses `require("@calcom/i18n/locales/en/common.json")` only inside `locale === "en"`. Every other locale is `import(\`./locales/${locale}/${ns}.json\`)`. The English file is the pinned catalog, and the locale that selects it is a request fact. The heading stays opaque.

Session and query values remain explicit source inputs. They are separate from this compiled string. Supplying `locale="en"` as a prop, as `Runtime` does, does not select the catalog.
