# Notable

Gestor de notas/calificaciones en Rust para Windows, Android y web (Linux solo compilando). Proyecto personal open
source: <https://github.com/malvarezdam/Notable> (licencia MIT).

## Estado

- **Versión publicada: 1.0.0** (tag `v1.0.0`, GitHub Releases: `.exe` portable de Windows sin instalador, APK `arm64` y
  `arm` firmados). Las Fases 0–10 de [PLAN.md](PLAN.md) están
  hechas; su "Registro de decisiones" explica el porqué de cada elección: leerlo antes de cambiar
  algo de fondo.
- No subir la versión ni crear tags/releases sin que el usuario lo pida. Para publicar, ver
  `docs/CONFIGURACION.md` §4.2 (versión en `Cargo.toml` y `app/src-tauri/tauri.conf.json`, luego tag).
- La versión sigue en 1.0.0 a pedido del usuario: los cambios nativos se publican reemplazando los
  archivos de la release `v1.0.0` (portable y APK), sin tag nuevo.
- Supabase (lo maneja el usuario en su panel): verificación de correo activa y SMTP propio con Gmail.
  La recuperación de contraseña necesita `{{ .Token }}` en la plantilla "Reset password".
  El texto "error 500" de la app no implica proyecto pausado: mirar Logs → Auth.
- Al probar la app en este PC, no usar la carpeta de datos real: compilar con otro `identifier`.
- Versión web publicada en <https://malvarezdam.github.io/Notable/> con cada push a `main`
  (`pages.yml`, GitHub Pages por Actions).
- Repo de GitHub configurado: Wiki desactivada, reporte privado de
  vulnerabilidades y Dependabot (alertas y arreglos) activados, secretos solo los de firma de Android.

## Reglas

- Toda regla de cálculo es **opcional y configurable por el usuario**; por defecto, promedio
  simple. No preguntar "¿cómo lo hace tu universidad?": ofrecer la opción (apagada por defecto).
- La lógica de cálculo vive en `notable-core` (sin IO) y **toda regla nueva lleva pruebas**.
- Idioma: todo texto visible va en español e inglés con `t!`/`tf!` (`notable-i18n`); nunca decidir
  algo comparando un texto traducido. Manuales con traducción (`*.en.md`, `docs/CONFIGURATION.md`):
  cambiar los dos. `PLAN.md`, `CHANGELOG.md` y comentarios solo en español; código e
  identificadores en inglés. Las pruebas en inglés van en su propio archivo (el idioma es global).
- Nunca subir secretos: solo la URL y la clave *publishable* de Supabase van en el repo
  (`crates/notable-sync/src/lib.rs`). La clave de firma de Android está fuera del repo, en
  `C:\Users\Victus\.android-keys\` (y como secretos de GitHub Actions).
- Datos guardados: campos nuevos con `#[serde(default)]`; cambios de SQLite como migración nueva
  en `crates/notable-store/src/schema.rs` (nunca editar una ya publicada).
- Acciones irreversibles o hacia afuera (borrar, ajustes del repo, secretos, releases): confirmar
  con el usuario antes.

## Estructura

| Carpeta | Qué hay |
|---|---|
| `crates/notable-core` | Árbol de nodos, cálculo (`calc.rs`), nota mínima (`goal.rs`), reglas opcionales (`rules.rs`). |
| `crates/notable-store` | SQLite (`rusqlite` bundled, `native.rs`), guardado web (`kv.rs`/`web.rs`, localStorage), migraciones, respaldo JSON. Las reglas de guardado deben ser iguales en ambos. |
| `crates/notable-sync` | Supabase: `supabase.rs` (`ureq`), `web.rs` (`fetch`), `protocol.rs` (común); sincronización bajar→aplicar→subir. |
| `crates/notable-state` | Estado de la app (árbol + guardado + pantallas), común a nativo y web; se prueba directo. |
| `crates/notable-api` | Tipos que intercambian app e interfaz (datos ya formateados); orden de listas (`sort.rs`). |
| `crates/notable-i18n` | Idioma actual (global del proceso) y macros `t!`/`tf!`. |
| `app/` | Interfaz Leptos 0.8 (CSR, WebAssembly, Trunk); `src/layout.rs`: navegación, orden, idioma y preferencias. Con la feature `web` (`src/web.rs`, `web/`) corre sin Tauri. |
| `app/src-tauri/` | App Tauri 2: comandos (`lib.rs`), hilo de sincronización (`sync.rs`). `gen/android` se versiona (firma en `app/build.gradle.kts`, márgenes en `MainActivity.kt`). |
| `supabase/schema.sql` | Tabla `items` con RLS (proyecto `augvbftjwvysrozyxvbh`). |
| `.github/workflows/` | `ci.yml` (fmt, clippy, pruebas), `release.yml` (tag `v*` → release) y `pages.yml` (web). |

## Comandos

```bash
cargo test --workspace --exclude notable-ui
cargo clippy --workspace --exclude notable-ui --all-targets -- -D warnings
cargo clippy -p notable-ui --target wasm32-unknown-unknown -- -D warnings
cargo clippy -p notable-ui --target wasm32-unknown-unknown --features web -- -D warnings
cd app/src-tauri && cargo tauri dev
powershell -ExecutionPolicy Bypass -File scripts/portable.ps1  # .exe portable en la carpeta principal
cd app/src-tauri && cargo tauri android build --apk --target aarch64   # requiere Modo para desarrolladores de Windows
```

- Probar la interfaz: el control de escritorio no alcanza la ventana de `tauri dev`; usar el
  emulador Android (`Medium_Phone_API_37.0`, `emulator -no-window` + `adb screencap`/`input`).
- La configuración que hace el usuario (Supabase, Android, secretos) está en
  [docs/CONFIGURACION.md](docs/CONFIGURACION.md).
