//! Interfaz de Notable. No calcula nada: le pide a la app (comandos Tauri) la pantalla ya lista
//! y le avisa de cada cambio; después de cada cambio vuelve a pedir la pantalla.

mod layout;
#[cfg(feature = "web")]
mod web;

use std::time::Duration;

use leptos::ev::KeyboardEvent;
use leptos::prelude::*;
use leptos::task::spawn_local;
use notable_api::{
    Account, Change, Destination, Details, ExemptionSettings, FactorSettings, GoalKind,
    MinimumSettings, Mode, ReplaceSettings, RulesSettings, Scale, ScaleSettings, Screen, SortBy,
    SyncStatus, format_grade, format_number, localize, parse_grade, sort_items,
};
use notable_i18n::{Lang, t, tf};
use serde::Serialize;
use serde::de::{DeserializeOwned, IgnoredAny};
use wasm_bindgen::JsCast;
#[cfg(not(feature = "web"))]
use wasm_bindgen::prelude::*;

use layout::{
    LanguageSelect, ListBar, NavButton, Sidebar, Toggled, dock_fits, load, nav_fits, save,
    starts_open, toggle_panel,
};

// ------------------------------------------------------------------ comandos

#[cfg(not(feature = "web"))]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;
}

/// Versión web: el comando corre aquí mismo, sin Tauri.
#[cfg(feature = "web")]
async fn call<A: Serialize, R: DeserializeOwned>(cmd: &str, args: &A) -> Result<R, String> {
    let args = serde_json::to_value(args).map_err(|e| e.to_string())?;
    let value = web::dispatch(cmd, args).await?;
    serde_json::from_value(value).map_err(|e| e.to_string())
}

#[cfg(not(feature = "web"))]
async fn call<A: Serialize, R: DeserializeOwned>(cmd: &str, args: &A) -> Result<R, String> {
    let args = serde_wasm_bindgen::to_value(args).map_err(|e| e.to_string())?;
    let value = invoke(cmd, args)
        .await
        .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")))?;
    serde_wasm_bindgen::from_value(value).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct ViewArgs {
    view: Option<String>,
}

#[derive(Serialize)]
struct IdArgs {
    id: String,
}

#[derive(Serialize)]
struct CreateArgs {
    parent: Option<String>,
    name: String,
}

#[derive(Serialize)]
struct RenameArgs {
    id: String,
    name: String,
}

#[derive(Serialize)]
struct GradeArgs {
    id: String,
    grade: Option<f64>,
}

#[derive(Serialize)]
struct ShiftArgs {
    id: String,
    delta: i32,
}

#[derive(Serialize)]
struct MoveArgs {
    id: String,
    parent: Option<String>,
}

#[derive(Serialize)]
struct NoArgs {}

#[derive(Serialize)]
struct PasswordArgs {
    current: String,
    password: String,
}

#[derive(Serialize)]
struct EmailArgs {
    email: String,
}

#[derive(Serialize)]
struct ResetArgs {
    email: String,
    code: String,
    password: String,
}

#[derive(Serialize)]
struct LoginArgs {
    email: String,
    password: String,
}

#[derive(Serialize)]
struct UpdateArgs {
    id: String,
    change: Change,
}

// ------------------------------------------------------------------ estado

#[derive(Clone, PartialEq)]
enum Toast {
    Error(String),
    Deleted { id: String, name: String },
}

/// Estado de la interfaz, compartido por contexto.
#[derive(Clone, Copy)]
struct Ctx {
    /// Nodo que se está viendo (`None` = inicio).
    view: RwSignal<Option<String>>,
    screen: RwSignal<Screen>,
    toast: RwSignal<Option<Toast>>,
    /// Panel de ajustes del nodo actual abierto.
    settings: RwSignal<bool>,
    /// Estado de la cuenta y la sincronización.
    account: RwSignal<Account>,
    /// Panel de cuenta abierto.
    account_open: RwSignal<bool>,
    /// Nodo que se está moviendo (id, nombre): abre el diálogo "Mover a…".
    moving: RwSignal<Option<(String, String)>>,
    /// Idioma: al cambiar se vuelve a dibujar todo.
    lang: RwSignal<Lang>,
    /// Panel de navegación abierto, y lo que se desplegó a mano en él.
    nav: RwSignal<bool>,
    nav_toggled: RwSignal<Toggled>,
    sort: RwSignal<SortBy>,
    /// Ver como tarjetas: en el inicio y en lo demás se elige por separado.
    cards_home: RwSignal<bool>,
    cards_inside: RwSignal<bool>,
    /// Fila que se está arrastrando.
    dragging: RwSignal<Option<String>>,
}

impl Ctx {
    /// Vuelve a pedir la pantalla del nodo actual.
    fn reload(self) {
        spawn_local(async move {
            let view = self.view.get_untracked();
            match call::<_, Screen>("screen", &ViewArgs { view: view.clone() }).await {
                Ok(screen) => {
                    // Si el nodo ya no existe, la app muestra un ancestro.
                    let shown = screen.current.as_ref().map(|c| c.id.clone());
                    if shown != view {
                        self.view.set(shown);
                    }
                    self.screen.set(screen);
                }
                Err(e) => self.error(e),
            }
        });
    }

    fn go(self, view: Option<String>) {
        // Los paneles que no caben al lado se cierran al ir a otra parte.
        if view != self.view.get_untracked() && !dock_fits() {
            self.settings.set(false);
        }
        if !nav_fits() {
            self.nav.set(false);
        }
        self.view.set(view);
        self.reload();
    }

    fn at_home(self) -> bool {
        self.screen.with(|s| s.path.is_empty())
    }

    fn cards(self) -> bool {
        if self.at_home() {
            self.cards_home.get()
        } else {
            self.cards_inside.get()
        }
    }

    fn set_cards(self, cards: bool) {
        let (signal, key) = if self.at_home() {
            (self.cards_home, "view.home")
        } else {
            (self.cards_inside, "view.inside")
        };
        signal.set(cards);
        save(key, if cards { "cards" } else { "list" });
    }

    fn error(self, message: String) {
        self.toast.set(Some(Toast::Error(message)));
    }

    /// Ejecuta un comando que cambia algo; si sale bien llama a `then`. Siempre recarga.
    fn run<A: Serialize + 'static>(
        self,
        cmd: &'static str,
        args: A,
        then: impl FnOnce(Self) + 'static,
    ) {
        spawn_local(async move {
            match call::<_, IgnoredAny>(cmd, &args).await {
                Ok(_) => then(self),
                Err(e) => self.error(e),
            }
            self.reload();
        });
    }

    /// Cambia un ajuste de un nodo.
    fn update(self, id: String, change: Change) {
        self.run("update", UpdateArgs { id, change }, |_| {});
    }

    /// Cambia un ajuste del nodo actual.
    fn update_current(self, change: Change) {
        if let Some(id) = self.current_id() {
            self.update(id, change);
        }
    }

    fn current_id(self) -> Option<String> {
        self.screen
            .with_untracked(|s| s.current.as_ref().map(|c| c.id.clone()))
    }

    /// Pide el estado de la cuenta; si llegaron cambios de otro dispositivo, recarga la pantalla.
    fn poll_account(self) {
        spawn_local(async move {
            if let Ok(account) = call::<_, Account>("account", &NoArgs {}).await {
                let changed = account.revision != self.account.get_untracked().revision;
                if self.account.get_untracked() != account {
                    self.account.set(account);
                }
                if changed {
                    self.reload();
                }
            }
        });
    }
}

// ------------------------------------------------------------------ tema

const THEMES: [&str; 3] = ["", "light", "dark"];

fn theme_label(theme: &str) -> &'static str {
    match theme {
        "light" => t!("Tema: claro", "Theme: light"),
        "dark" => t!("Tema: oscuro", "Theme: dark"),
        _ => t!("Tema: sistema", "Theme: system"),
    }
}

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

fn apply_theme(theme: &str) {
    if let Some(root) = document().document_element() {
        let _ = if theme.is_empty() {
            root.remove_attribute("data-theme")
        } else {
            root.set_attribute("data-theme", theme)
        };
    }
}

// ------------------------------------------------------------------ vistas

fn main() {
    console_error_panic_hook::set_once();
    if let Some(splash) = document().get_element_by_id("splash") {
        splash.remove();
    }
    leptos::mount::mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    let ctx = Ctx {
        view: RwSignal::new(None),
        screen: RwSignal::new(Screen::default()),
        toast: RwSignal::new(None),
        settings: RwSignal::new(starts_open("settings", dock_fits())),
        account: RwSignal::new(Account::default()),
        account_open: RwSignal::new(false),
        moving: RwSignal::new(None),
        lang: RwSignal::new(layout::start_language()),
        nav: RwSignal::new(starts_open("nav", nav_fits())),
        nav_toggled: RwSignal::new(Toggled::new()),
        sort: RwSignal::new(SortBy::from_code(&load("sort").unwrap_or_default())),
        cards_home: RwSignal::new(load("view.home").as_deref() != Some("list")),
        cards_inside: RwSignal::new(load("view.inside").as_deref() == Some("cards")),
        dragging: RwSignal::new(None),
    };
    provide_context(ctx);
    #[cfg(feature = "web")]
    web::start();
    layout::follow_window_size(ctx);
    layout::send_language(ctx);
    // El estado de la sincronización se consulta seguido (es local y barato).
    set_interval(move || ctx.poll_account(), Duration::from_secs(4));
    // Al volver la conexión, sincronizar al tiro.
    let _online = window_event_listener(leptos::ev::online, move |_| {
        ctx.run("sync_now", NoArgs {}, |ctx| ctx.poll_account());
    });

    // Los textos se eligen al dibujar: al cambiar el idioma se dibuja todo de nuevo.
    move || {
        ctx.lang.track();
        view! { <Shell /> }
    }
}

/// Barra superior, navegación a la izquierda, contenido al centro y ajustes a la derecha. En
/// pantallas angostas los costados se abren encima o arriba de la lista.
#[component]
fn Shell() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    // Los ajustes se vuelven a crear al pasar a otro nodo.
    let current = Memo::new(move |_| {
        ctx.screen
            .with(|s| s.current.as_ref().map(|c| c.id.clone()))
    });
    let settings_for = Memo::new(move |_| current.get().filter(|_| ctx.settings.get()));

    view! {
        <header class="topbar">
            <NavButton />
            <BackButton />
            <Crumbs />
            <div class="tools">
                <SyncButton />
                <LanguageSelect />
                <ThemeButton />
            </div>
        </header>
        <div class="shell">
            <Show when=move || ctx.nav.get()>
                <Sidebar />
            </Show>
            <main>
                <div class="content" class:docked=move || settings_for.with(Option::is_some)>
                    <div class="head">
                        <Summary />
                    </div>
                    {move || settings_for.get().map(|_| view! { <SettingsPanel /> })}
                    <div class="body">
                        <ListBar />
                        <Children />
                        <AddForm />
                    </div>
                </div>
            </main>
        </div>
        <Show when=move || ctx.account_open.get()>
            <AccountDialog />
        </Show>
        <Show when=move || ctx.moving.with(Option::is_some)>
            <MoveDialog />
        </Show>
        <ToastView />
    }
}

/// Cierra un diálogo con Escape mientras está abierto.
fn close_on_escape(close: impl Fn() + 'static) {
    let listener = window_event_listener(leptos::ev::keydown, move |ev| {
        if ev.key() == "Escape" {
            close();
        }
    });
    on_cleanup(move || listener.remove());
}

#[component]
fn AccountDialog() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let close = move || ctx.account_open.set(false);
    close_on_escape(close);
    let title = t!("Cuenta y respaldo", "Account and backup");
    view! {
        <div class="backdrop" on:click=move |_| close()>
            <section
                class="dialog wide"
                role="dialog"
                aria-label=title
                on:click=|ev| ev.stop_propagation()
            >
                <div class="dialog-head">
                    <h2>{title}</h2>
                    <button class="icon" title=t!("Cerrar", "Close") aria-label=t!("Cerrar", "Close") on:click=move |_| close()>
                        "✕"
                    </button>
                </div>
                <AccountPanel />
            </section>
        </div>
    }
}

/// Indicador de sincronización; abre el panel de cuenta.
#[component]
fn SyncButton() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let look = move || {
        ctx.account.with(|a| match a.status {
            SyncStatus::SignedOut => ("☁", t!("Cuenta", "Account"), "sync off"),
            SyncStatus::Syncing => ("⟳", t!("Sincronizando", "Syncing"), "sync busy"),
            SyncStatus::Synced if a.pending > 0 => ("☁", t!("Pendiente", "Pending"), "sync busy"),
            SyncStatus::Synced => ("☁", t!("Al día", "Up to date"), "sync ok"),
            SyncStatus::Offline => ("☁", t!("Sin conexión", "Offline"), "sync warn"),
            SyncStatus::Error => ("⚠", "Error", "sync warn"),
        })
    };
    view! {
        <button
            class=move || format!("chip {}", look().2)
            class:on=move || ctx.account_open.get()
            title=move || ctx.account.with(|a| a.message.clone())
            on:click=move |_| ctx.account_open.update(|o| *o = !*o)
        >
            <span class="sync-icon">{move || look().0}</span>
            <span class="sync-text">{move || look().1}</span>
        </button>
    }
}

/// Campo de contraseña; Enter ejecuta `on_enter`.
#[component]
fn PasswordInput(
    value: RwSignal<String>,
    placeholder: &'static str,
    autocomplete: &'static str,
    on_enter: Callback<()>,
) -> impl IntoView {
    view! {
        <input
            class="text"
            type="password"
            placeholder=placeholder
            autocomplete=autocomplete
            prop:value=move || value.get()
            on:input=move |ev| value.set(event_target_value(&ev))
            on:keydown=move |ev: KeyboardEvent| {
                if ev.key() == "Enter" {
                    on_enter.run(())
                }
            }
        />
    }
}

/// Panel de cuenta: entrar, crear cuenta, estado y cerrar sesión. La cuenta es opcional.
#[component]
fn AccountPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let note = RwSignal::new(None::<String>);

    let login = move |sign_up: bool| {
        let args = LoginArgs {
            email: email.get_untracked(),
            password: password.get_untracked(),
        };
        if args.email.trim().is_empty() || args.password.is_empty() {
            note.set(Some(
                t!(
                    "Escribe tu correo y una contraseña.",
                    "Enter your email and a password."
                )
                .into(),
            ));
            return;
        }
        busy.set(true);
        note.set(None);
        spawn_local(async move {
            let result = if sign_up {
                call::<_, String>("sign_up", &args).await.map(Some)
            } else {
                call::<_, IgnoredAny>("sign_in", &args).await.map(|_| None)
            };
            busy.set(false);
            match result {
                Ok(message) => {
                    password.set(String::new());
                    note.set(message);
                }
                Err(e) => note.set(Some(e)),
            }
            ctx.poll_account();
        });
    };
    let sign_out = move |_| {
        spawn_local(async move {
            if let Err(e) = call::<_, IgnoredAny>("sign_out", &NoArgs {}).await {
                ctx.error(e);
            }
            note.set(None);
            ctx.poll_account();
        });
    };
    let sync_now = move |_| ctx.run("sync_now", NoArgs {}, |ctx| ctx.poll_account());

    // Cambiar la contraseña (con sesión iniciada).
    let changing = RwSignal::new(false);
    let current = RwSignal::new(String::new());
    let new_password = RwSignal::new(String::new());
    let repeat = RwSignal::new(String::new());
    let clear_passwords = move || {
        current.set(String::new());
        new_password.set(String::new());
        repeat.set(String::new());
    };
    let change_password = move || {
        let args = PasswordArgs {
            current: current.get_untracked(),
            password: new_password.get_untracked(),
        };
        if args.current.is_empty() || args.password.is_empty() {
            note.set(Some(
                t!(
                    "Escribe tu contraseña actual y la nueva.",
                    "Enter your current password and the new one."
                )
                .into(),
            ));
            return;
        }
        if args.password != repeat.get_untracked() {
            note.set(Some(
                t!(
                    "Las contraseñas nuevas no coinciden.",
                    "The new passwords do not match."
                )
                .into(),
            ));
            return;
        }
        busy.set(true);
        note.set(None);
        spawn_local(async move {
            let result = call::<_, String>("change_password", &args).await;
            busy.set(false);
            match result {
                Ok(message) => {
                    clear_passwords();
                    changing.set(false);
                    note.set(Some(message));
                }
                Err(e) => note.set(Some(e)),
            }
            ctx.poll_account();
        });
    };

    // Recuperar una contraseña olvidada (sin sesión): se pide un código por correo.
    let forgot = RwSignal::new(false);
    let code_sent = RwSignal::new(false);
    let code = RwSignal::new(String::new());
    let send_code = move || {
        let args = EmailArgs {
            email: email.get_untracked(),
        };
        if args.email.trim().is_empty() {
            note.set(Some(t!("Escribe tu correo.", "Enter your email.").into()));
            return;
        }
        busy.set(true);
        note.set(None);
        spawn_local(async move {
            let result = call::<_, String>("send_recovery", &args).await;
            busy.set(false);
            match result {
                Ok(message) => {
                    code_sent.set(true);
                    note.set(Some(message));
                }
                Err(e) => note.set(Some(e)),
            }
        });
    };
    let reset_password = move || {
        let args = ResetArgs {
            email: email.get_untracked(),
            code: code.get_untracked(),
            password: new_password.get_untracked(),
        };
        if args.code.trim().is_empty() || args.password.is_empty() {
            note.set(Some(
                t!(
                    "Escribe el código y la contraseña nueva.",
                    "Enter the code and the new password."
                )
                .into(),
            ));
            return;
        }
        if args.password != repeat.get_untracked() {
            note.set(Some(
                t!(
                    "Las contraseñas nuevas no coinciden.",
                    "The new passwords do not match."
                )
                .into(),
            ));
            return;
        }
        busy.set(true);
        note.set(None);
        spawn_local(async move {
            let result = call::<_, String>("reset_password", &args).await;
            busy.set(false);
            match result {
                Ok(message) => {
                    clear_passwords();
                    code.set(String::new());
                    forgot.set(false);
                    code_sent.set(false);
                    note.set(Some(message));
                }
                Err(e) => note.set(Some(e)),
            }
            ctx.poll_account();
        });
    };

    // Respaldo en archivo (sin cuenta). `None` = el usuario canceló el diálogo.
    let backup = move |cmd: &'static str| {
        busy.set(true);
        note.set(None);
        spawn_local(async move {
            match call::<_, Option<String>>(cmd, &NoArgs {}).await {
                Ok(message) => note.set(message),
                Err(e) => note.set(Some(e)),
            }
            busy.set(false);
            ctx.reload();
            ctx.poll_account();
        });
    };

    let signed_in = move || ctx.account.with(|a| a.email.is_some());
    let pending = move || {
        ctx.account.with(|a| match a.pending {
            0 => String::new(),
            1 => t!("1 cambio por subir.", "1 change to upload.").into(),
            n => tf!("{n} cambios por subir.", "{n} changes to upload."),
        })
    };

    view! {
        <div class="account">
            <Show
                when=signed_in
                fallback=move || {
                    view! {
                        <p class="hint">
                            {t!("Opcional: con una cuenta tus notas se sincronizan entre el PC y el teléfono. Sin cuenta todo funciona igual, solo en este dispositivo.", "Optional: with an account your grades sync between your computer and phone. Without one everything works the same, only on this device.")}
                        </p>
                        <div class="login">
                            <input
                                class="text"
                                type="email"
                                placeholder=t!("Correo", "Email")
                                autocomplete="email"
                                prop:value=move || email.get()
                                on:input=move |ev| email.set(event_target_value(&ev))
                            />
                            <input
                                class="text"
                                type="password"
                                placeholder=t!("Contraseña", "Password")
                                autocomplete="current-password"
                                prop:value=move || password.get()
                                on:input=move |ev| password.set(event_target_value(&ev))
                                on:keydown=move |ev: KeyboardEvent| {
                                    if ev.key() == "Enter" {
                                        login(false)
                                    }
                                }
                            />
                            <div class="buttons">
                                <button class="primary" disabled=move || busy.get() on:click=move |_| login(false)>
                                    {t!("Entrar", "Sign in")}
                                </button>
                                <button class="chip" disabled=move || busy.get() on:click=move |_| login(true)>
                                    {t!("Crear cuenta", "Create account")}
                                </button>
                                <button
                                    class="chip"
                                    on:click=move |_| {
                                        clear_passwords();
                                        code.set(String::new());
                                        code_sent.set(false);
                                        note.set(None);
                                        forgot.update(|f| *f = !*f);
                                    }
                                >
                                    {t!("Olvidé mi contraseña", "Forgot my password")}
                                </button>
                            </div>
                            <Show when=move || forgot.get()>
                                <p class="hint">
                                    {t!("Escribe tu correo arriba y te enviaremos un código para crear una contraseña nueva.", "Enter your email above and we will send you a code to create a new password.")}
                                </p>
                                <div class="buttons">
                                    <button class="chip" disabled=move || busy.get() on:click=move |_| send_code()>
                                        {move || if code_sent.get() { t!("Reenviar código", "Resend code") } else { t!("Enviar código", "Send code") }}
                                    </button>
                                </div>
                                <Show when=move || code_sent.get()>
                                    <input
                                        class="text"
                                        inputmode="numeric"
                                        placeholder=t!("Código del correo", "Code from the email")
                                        autocomplete="one-time-code"
                                        prop:value=move || code.get()
                                        on:input=move |ev| code.set(event_target_value(&ev))
                                    />
                                    <PasswordInput value=new_password placeholder=t!("Contraseña nueva", "New password") autocomplete="new-password" on_enter=Callback::new(move |_| reset_password()) />
                                    <PasswordInput value=repeat placeholder=t!("Repite la contraseña nueva", "Repeat the new password") autocomplete="new-password" on_enter=Callback::new(move |_| reset_password()) />
                                    <div class="buttons">
                                        <button class="primary" disabled=move || busy.get() on:click=move |_| reset_password()>
                                            {t!("Guardar contraseña", "Save password")}
                                        </button>
                                    </div>
                                </Show>
                            </Show>
                        </div>
                        <p class="hint">{move || ctx.account.with(|a| a.message.clone())}</p>
                    }
                }
            >
                <div class="field">
                    <span class="label">{move || ctx.account.with(|a| a.email.clone().unwrap_or_default())}</span>
                    <span class="hint">{move || ctx.account.with(|a| a.message.clone())} " " {pending}</span>
                </div>
                <div class="buttons">
                    <button class="chip" on:click=sync_now>{t!("Sincronizar ahora", "Sync now")}</button>
                    <button class="chip" on:click=move |_| {
                        clear_passwords();
                        note.set(None);
                        changing.update(|c| *c = !*c);
                    }>{t!("Cambiar contraseña", "Change password")}</button>
                    <button class="chip" on:click=sign_out>{t!("Cerrar sesión", "Sign out")}</button>
                </div>
                <Show when=move || changing.get()>
                    <div class="login">
                        <PasswordInput value=current placeholder=t!("Contraseña actual", "Current password") autocomplete="current-password" on_enter=Callback::new(move |_| change_password()) />
                        <PasswordInput value=new_password placeholder=t!("Contraseña nueva", "New password") autocomplete="new-password" on_enter=Callback::new(move |_| change_password()) />
                        <PasswordInput value=repeat placeholder=t!("Repite la contraseña nueva", "Repeat the new password") autocomplete="new-password" on_enter=Callback::new(move |_| change_password()) />
                        <div class="buttons">
                            <button class="primary" disabled=move || busy.get() on:click=move |_| change_password()>
                                {t!("Guardar contraseña", "Save password")}
                            </button>
                        </div>
                    </div>
                </Show>
                <p class="hint">{t!("Al cerrar sesión tus notas se quedan en este dispositivo.", "When you sign out, your grades stay on this device.")}</p>
            </Show>
            <div class="field backup">
                <span class="label">{t!("Respaldo en archivo", "File backup")}</span>
                <span class="hint">
                    {t!("Guarda todo en un archivo para tenerlo a salvo o pasarlo a otro dispositivo. Importar agrega lo del archivo sin borrar lo que ya tienes.", "Save everything to a file to keep it safe or move it to another device. Importing adds what is in the file without deleting what you already have.")}
                </span>
                <div class="buttons">
                    <button class="chip" disabled=move || busy.get() on:click=move |_| backup("export_backup")>
                        {t!("Exportar respaldo", "Export backup")}
                    </button>
                    <button class="chip" disabled=move || busy.get() on:click=move |_| backup("import_backup")>
                        {t!("Importar respaldo", "Import backup")}
                    </button>
                </div>
            </div>
            {move || note.get().map(|n| view! { <p class="note">{n}</p> })}
        </div>
    }
}

#[component]
fn ThemeButton() -> impl IntoView {
    let saved = load("theme").unwrap_or_default();
    let index = RwSignal::new(THEMES.iter().position(|t| *t == saved).unwrap_or(0));
    apply_theme(THEMES[index.get_untracked()]);
    let next = move |_| {
        let i = (index.get_untracked() + 1) % THEMES.len();
        index.set(i);
        let theme = THEMES[i];
        apply_theme(theme);
        save("theme", theme);
    };
    let icon = move || match THEMES[index.get()] {
        "light" => "☀",
        "dark" => "☾",
        _ => "◐",
    };
    view! {
        <button class="icon theme" title=move || theme_label(THEMES[index.get()]) on:click=next>
            {icon}
        </button>
    }
}

/// Sube un nivel desde la carpeta actual; en Inicio no se muestra.
#[component]
fn BackButton() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let go_back = move |_| {
        let parent = ctx.screen.with(|s| {
            s.path
                .len()
                .checked_sub(2)
                .map(|index| s.path[index].id.clone())
        });
        ctx.go(parent);
    };
    view! {
        <Show when=move || ctx.screen.with(|s| !s.path.is_empty())>
            <button class="back" title=t!("Volver", "Back") aria-label=t!("Volver", "Back") on:click=go_back>
                "←"
            </button>
        </Show>
    }
}

/// Migas de pan: Inicio › Carrera › Ramo…
#[component]
fn Crumbs() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <nav class="crumbs">
            <button
                class:here=move || ctx.screen.with(|s| s.path.is_empty())
                on:click=move |_| ctx.go(None)
            >
                {t!("Inicio", "Home")}
            </button>
            {move || {
                let path = ctx.screen.with(|s| s.path.clone());
                let last = path.len().saturating_sub(1);
                path.into_iter()
                    .enumerate()
                    .map(|(i, crumb)| {
                        let id = crumb.id.clone();
                        view! {
                            <span>"›"</span>
                            <button class:here={i == last} on:click=move |_| ctx.go(Some(id.clone()))>
                                {crumb.name}
                            </button>
                        }
                    })
                    .collect_view()
            }}
        </nav>
    }
}

/// Tarjeta con el nombre y la nota del nodo actual, la barra de acciones, el objetivo y los
/// avisos.
#[component]
fn Summary() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let details = Memo::new(move |_| ctx.screen.with(|s| s.details.clone()));
    move || {
        ctx.screen.with(|s| s.current.clone()).map(|item| {
            let state = if item.complete {
                t!("Nota final", "Final grade")
            } else if item.value.is_some() {
                t!("Nota parcial, con lo ingresado", "Partial grade, with what is entered")
            } else {
                t!("Sin notas todavía", "No grades yet")
            };
            let class = match item.passed {
                Some(true) => "big pass",
                Some(false) => "big fail",
                None => "big",
            };
            let has_children = !item.is_leaf;
            let weighted =
                move || details.with(|d| d.as_ref().is_some_and(|d| d.mode == Mode::Weighted));
            let toggle_weighting = move |_| {
                let mode = if weighted() {
                    Mode::Simple
                } else {
                    Mode::Weighted
                };
                ctx.update_current(Change::Mode(mode));
            };
            let credits =
                move || details.with(|d| d.as_ref().is_some_and(|d| d.mode == Mode::Credits));
            view! {
                <section class="summary">
                    <div class="title">
                        <h1>{item.name}</h1>
                        <div class="state">{state}</div>
                    </div>
                    <div class=class>{item.display}</div>
                </section>
                <div class="toolbar">
                    <Show when=move || has_children>
                        <button
                            class="chip"
                            class:on=weighted
                            title=t!("Usar pesos en vez de promedio simple", "Use weights instead of a simple average")
                            on:click=toggle_weighting
                        >
                            {move || if weighted() { t!("Ponderado ✓", "Weighted ✓") } else { t!("Ponderar", "Use weights") }}
                        </button>
                        <Show when=credits>
                            <span class="chip on static">{t!("Por créditos", "By credits")}</span>
                        </Show>
                    </Show>
                    <button
                        class="chip"
                        class:on=move || ctx.settings.get()
                        on:click=move |_| toggle_panel(ctx.settings, "settings", dock_fits())
                    >
                        {t!("⚙ Ajustes", "⚙ Settings")}
                    </button>
                </div>
                <GoalCard />
                {move || {
                    details
                        .with(|d| d.as_ref().map(|d| d.warnings.clone()).unwrap_or_default())
                        .into_iter()
                        .map(|w| view! { <p class="warning">"⚠ " {w}</p> })
                        .collect_view()
                }}
            }
        })
    }
}

/// "Necesitas X en …" cuando el nodo tiene objetivo.
#[component]
fn GoalCard() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    move || {
        ctx.screen
            .with(|s| s.details.as_ref().and_then(|d| d.goal.clone()))
            .map(|goal| {
                let class = match goal.kind {
                    GoalKind::Needed => "goal",
                    GoalKind::Met => "goal met",
                    GoalKind::Unreachable => "goal unreachable",
                };
                view! {
                    <section class=class>
                        <strong>{goal.title}</strong>
                        <span>{goal.detail}</span>
                    </section>
                }
            })
    }
}

#[component]
fn Children() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let empty_text = move || {
        if ctx.screen.with(|s| s.path.is_empty()) {
            t!(
                "Agrega lo que quieras organizar: una carrera, un año o un ramo.",
                "Add whatever you want to organize: a degree, a year or a course."
            )
        } else {
            t!(
                "Todavía no hay nada aquí. Agrega evaluaciones o secciones abajo.",
                "Nothing here yet. Add assessments or sections below."
            )
        }
    };
    // Las filas se identifican solo por id: al cambiar una nota la fila se actualiza en el lugar
    // (no se vuelve a crear), así no se pierde el foco al pasar de una nota a la siguiente.
    let ids = move || {
        let mut items = ctx.screen.with(|s| s.children.clone());
        sort_items(&mut items, ctx.sort.get());
        items.into_iter().map(|i| i.id).collect::<Vec<_>>()
    };
    let mode = Memo::new(move |_| {
        ctx.screen
            .with(|s| s.details.as_ref().map_or(Mode::Simple, |d| d.mode))
    });
    // Con "respecto a" la columna del peso es más ancha.
    let bases = move || mode.get() == Mode::Weighted && ctx.screen.with(|s| s.path.len() >= 2);
    view! {
        <Show
            when=move || ctx.screen.with(|s| !s.children.is_empty())
            fallback=move || view! { <p class="empty">{empty_text}</p> }
        >
            <div class="list-head" class:cards=move || ctx.cards() class:bases=bases aria-hidden="true">
                <span class="main">{t!("Nombre", "Name")}</span>
                {move || match mode.get() {
                    Mode::Simple => None,
                    Mode::Weighted => Some(t!("Peso", "Weight")),
                    Mode::Credits => Some(t!("Créditos", "Credits")),
                }
                    .map(|label| view! { <span class="weight">{label}</span> })}
                <span class="grade">{t!("Nota", "Grade")}</span>
                <span class="actions"></span>
            </div>
            <ul class="list" class:cards=move || ctx.cards() class:bases=bases>
                <For each=ids key=|id| id.clone() children=|id| view! { <Row id /> } />
            </ul>
        </Show>
    }
}

/// Texto con que se muestra una nota ingresada para editarla.
fn input_text(grade: f64, scale: Scale) -> String {
    let formatted = format_grade(grade, scale.decimals);
    if parse_grade(&formatted) == Ok(Some(grade)) {
        formatted
    } else {
        localize(&grade.to_string())
    }
}

/// Pasa el foco al siguiente campo de nota (Enter en una nota).
fn focus_next_grade(current: &web_sys::EventTarget) {
    let Ok(list) = document().query_selector_all("input.grade-input") else {
        return;
    };
    let current = current.dyn_ref::<web_sys::Node>();
    let mut found = false;
    for i in 0..list.length() {
        let Some(node) = list.item(i) else { continue };
        if found {
            if let Ok(input) = node.dyn_into::<web_sys::HtmlElement>() {
                let _ = input.focus();
            }
            return;
        }
        found = node.is_same_node(current);
    }
    // Era la última: salir del campo para que se guarde.
    if let Some(input) = current.and_then(|n| n.dyn_ref::<web_sys::HtmlElement>()) {
        let _ = input.blur();
    }
}

/// Campo de número (nota, peso, créditos). Guarda al salir del campo o con Enter; vacío = sin
/// valor.
#[component]
fn NumberField(
    #[prop(into)] value: Signal<Option<f64>>,
    on_set: Callback<Option<f64>>,
    #[prop(optional)] placeholder: &'static str,
    #[prop(optional)] class: &'static str,
    #[prop(optional)] title: &'static str,
) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let text = RwSignal::new(String::new());
    Effect::new(move |_| {
        let v = value.get();
        if parse_grade(&text.get_untracked()) != Ok(v) {
            text.set(v.map(format_number).unwrap_or_default());
        }
    });
    let invalid = move || parse_grade(&text.get()).is_err();
    view! {
        <input
            class=format!("number {class}")
            class:invalid=invalid
            inputmode="decimal"
            placeholder=placeholder
            title=title
            prop:value=move || text.get()
            on:input=move |ev| text.set(event_target_value(&ev))
            on:keydown=move |ev: KeyboardEvent| {
                if ev.key() == "Enter"
                    && let Some(input) = ev
                        .target()
                        .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
                {
                    let _ = input.blur();
                }
            }
            on:change=move |_| match parse_grade(&text.get_untracked()) {
                Ok(new) if new != value.get_untracked() => on_set.run(new),
                Ok(_) => {}
                Err(e) => ctx.error(e),
            }
        />
    }
}

#[component]
fn Row(id: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    // Los datos de la fila salen de la pantalla actual y se actualizan solos.
    let item = Memo::new({
        let id = id.clone();
        move |_| {
            ctx.screen
                .with(|s| s.children.iter().find(|i| i.id == id).cloned())
        }
    });
    let parent_mode = Memo::new(move |_| {
        ctx.screen
            .with(|s| s.details.as_ref().map_or(Mode::Simple, |d| d.mode))
    });
    let name = move || item.with(|i| i.as_ref().map(|i| i.name.clone()).unwrap_or_default());
    let children = move || item.with(|i| i.as_ref().map_or(0, |i| i.children));
    let is_leaf = Memo::new(move |_| item.with(|i| i.as_ref().is_some_and(|i| i.is_leaf)));

    // Renombrar en el lugar.
    let editing = RwSignal::new(false);
    let draft = RwSignal::new(String::new());
    let input_ref = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if let Some(input) = input_ref.get() {
            let _ = input.focus();
            input.select();
        }
    });
    let commit_rename = {
        let id = id.clone();
        move || {
            if editing.get_untracked() {
                editing.set(false);
                let args = RenameArgs {
                    id: id.clone(),
                    name: draft.get_untracked(),
                };
                ctx.run("rename", args, |_| {});
            }
        }
    };

    let name_view = {
        let id = id.clone();
        move || {
            if editing.get() {
                let on_enter = commit_rename.clone();
                let on_blur = commit_rename.clone();
                let shift = {
                    let id = id.clone();
                    move |delta: i32| {
                        let args = ShiftArgs {
                            id: id.clone(),
                            delta,
                        };
                        ctx.run("shift", args, |_| {});
                    }
                };
                let up = shift.clone();
                view! {
                    <div class="editing">
                        <input
                            class="text"
                            node_ref=input_ref
                            prop:value=move || draft.get()
                            on:input=move |ev| draft.set(event_target_value(&ev))
                            on:keydown=move |ev: KeyboardEvent| match ev.key().as_str() {
                                "Enter" => on_enter(),
                                "Escape" => editing.set(false),
                                _ => {}
                            }
                            on:blur=move |_| on_blur()
                        />
                        // `mousedown` + preventDefault: mover sin perder el foco del nombre.
                        <button
                            class="icon"
                            disabled=move || ctx.sort.get() != SortBy::Manual
                            title=t!("Subir", "Move up")
                            on:mousedown=move |ev| {
                                ev.prevent_default();
                                up(-1)
                            }
                        >
                            "↑"
                        </button>
                        <button
                            class="icon"
                            disabled=move || ctx.sort.get() != SortBy::Manual
                            title=t!("Bajar", "Move down")
                            on:mousedown=move |ev| {
                                ev.prevent_default();
                                shift(1)
                            }
                        >
                            "↓"
                        </button>
                    </div>
                }
                .into_any()
            } else {
                let id = id.clone();
                let meta = move || {
                    item.with(|i| {
                        let Some(i) = i else { return Vec::new() };
                        let mut tags = Vec::new();
                        if let Some(e) = &i.effect {
                            tags.push(("effect", e.clone()));
                        }
                        for b in &i.badges {
                            tags.push(("badge", b.clone()));
                        }
                        if let Some(n) = &i.weight_note {
                            tags.push(("note", n.clone()));
                        }
                        for w in &i.warnings {
                            tags.push(("warn", format!("⚠ {w}")));
                        }
                        tags
                    })
                };
                view! {
                    <div class="main">
                        <button class="name" title=t!("Abrir", "Open") on:click=move |_| ctx.go(Some(id.clone()))>
                            {name}
                            {move || {
                                let n = children();
                                (n > 0).then(|| view! { <span class="count">{n}</span> })
                            }}
                        </button>
                        {move || {
                            let tags = meta();
                            (!tags.is_empty())
                                .then(|| {
                                    view! {
                                        <div class="meta">
                                            {tags
                                                .into_iter()
                                                .map(|(class, text)| view! { <span class=class>{text}</span> })
                                                .collect_view()}
                                        </div>
                                    }
                                })
                        }}
                    </div>
                }
                .into_any()
            }
        }
    };

    // Peso (si el padre pondera) o créditos (si promedia por créditos).
    let is_factor = Memo::new(move |_| item.with(|i| i.as_ref().is_some_and(|i| i.is_factor)));
    let weight_view = {
        let id = id.clone();
        move || match parent_mode.get() {
            // Un factor no lleva peso; el espacio mantiene las columnas alineadas.
            Mode::Weighted | Mode::Credits if is_factor.get() => {
                view! { <div class="weight empty-cell"></div> }.into_any()
            }
            Mode::Weighted => {
                let id_w = id.clone();
                let id_b = id.clone();
                let value =
                    Signal::derive(move || item.with(|i| i.as_ref().and_then(|i| i.weight)));
                let on_set = Callback::new(move |w| ctx.update(id_w.clone(), Change::Weight(w)));
                // "Respecto a": el padre (actual) o un nivel de más arriba.
                let bases = move || {
                    ctx.screen.with(|s| {
                        s.path
                            .iter()
                            .rev()
                            .map(|c| (c.id.clone(), c.name.clone()))
                            .collect::<Vec<_>>()
                    })
                };
                let current_base = move || {
                    item.with(|i| i.as_ref().and_then(|i| i.weight_base.clone()))
                        .unwrap_or_default()
                };
                let show_bases = move || ctx.screen.with(|s| s.path.len() >= 2);
                view! {
                    <div class="weight">
                        <NumberField value on_set placeholder="%" class="pct" title=t!("Peso en %", "Weight in %") />
                        <span class="unit">"%"</span>
                        <Show when=show_bases>
                            {
                                let id_b = id_b.clone();
                                view! {
                                    <select
                                        class="base"
                                        title=t!("Respecto a qué nivel se expresa el peso", "Which level the weight is relative to")
                                        on:change=move |ev| {
                                            let value = event_target_value(&ev);
                                            let base = (!value.is_empty()).then_some(value);
                                            ctx.update(id_b.clone(), Change::WeightBase(base));
                                        }
                                    >
                                        {move || {
                                            let current = current_base();
                                            bases()
                                                .into_iter()
                                                .enumerate()
                                                .map(|(i, (bid, bname))| {
                                                    let value = if i == 0 { String::new() } else { bid };
                                                    let selected = value == current;
                                                    view! {
                                                        <option value=value.clone() selected=selected>
                                                            {tf!("de {bname}", "of {bname}")}
                                                        </option>
                                                    }
                                                })
                                                .collect_view()
                                        }}
                                    </select>
                                }
                            }
                        </Show>
                    </div>
                }
                .into_any()
            }
            Mode::Credits => {
                let id = id.clone();
                let value =
                    Signal::derive(move || item.with(|i| i.as_ref().and_then(|i| i.credits)));
                let on_set = Callback::new(move |c| ctx.update(id.clone(), Change::Credits(c)));
                view! {
                    <div class="weight">
                        <NumberField value on_set placeholder="cr." class="pct" title=t!("Créditos", "Credits") />
                        <span class="unit">"cr."</span>
                    </div>
                }
                .into_any()
            }
            Mode::Simple => ().into_any(),
        }
    };

    let grade_view = {
        let id = id.clone();
        move || {
            if is_leaf.get() {
                let grade = Memo::new(move |_| item.with(|i| i.as_ref().and_then(|i| i.grade)));
                let scale = Memo::new(move |_| {
                    item.with(|i| {
                        i.as_ref().map_or(
                            Scale {
                                min: 1.0,
                                max: 7.0,
                                decimals: 1,
                            },
                            |i| i.scale,
                        )
                    })
                });
                let text = RwSignal::new(String::new());
                // Mostrar la nota guardada, salvo que lo escrito ya sea esa nota.
                Effect::new(move |_| {
                    let g = grade.get();
                    if parse_grade(&text.get_untracked()) != Ok(g) {
                        text.set(
                            g.map(|g| input_text(g, scale.get_untracked()))
                                .unwrap_or_default(),
                        );
                    }
                });
                let invalid = move || match parse_grade(&text.get()) {
                    Ok(Some(g)) => !scale.get().contains(g),
                    Ok(None) => false,
                    Err(_) => true,
                };
                let title = move || {
                    let s = scale.get();
                    tf!(
                        "Nota de {} a {}",
                        "Grade from {} to {}",
                        format_grade(s.min, s.decimals),
                        format_grade(s.max, s.decimals)
                    )
                };
                let failed =
                    move || item.with(|i| i.as_ref().is_some_and(|i| i.passed == Some(false)));
                let id = id.clone();
                view! {
                    <input
                        class="grade-input"
                        class:invalid=invalid
                        class:fail=failed
                        inputmode="decimal"
                        placeholder="—"
                        title=title
                        prop:value=move || text.get()
                        on:input=move |ev| text.set(event_target_value(&ev))
                        on:keydown=move |ev: KeyboardEvent| {
                            if ev.key() == "Enter" {
                                ev.prevent_default();
                                if let Some(target) = ev.target() {
                                    focus_next_grade(&target);
                                }
                            }
                        }
                        on:change=move |_| match parse_grade(&text.get_untracked()) {
                            Ok(new) if new != grade.get_untracked() => {
                                let args = GradeArgs { id: id.clone(), grade: new };
                                ctx.run("set_grade", args, |_| {});
                            }
                            Ok(_) => {}
                            Err(e) => ctx.error(e),
                        }
                    />
                }
                .into_any()
            } else {
                let display = move || {
                    item.with(|i| i.as_ref().map(|i| i.display.clone()).unwrap_or_default())
                };
                let partial = move || item.with(|i| i.as_ref().is_some_and(|i| !i.complete));
                let passed = move || item.with(|i| i.as_ref().and_then(|i| i.passed));
                view! {
                    <span
                        class="grade"
                        class:partial=partial
                        class:pass=move || passed() == Some(true)
                        class:fail=move || passed() == Some(false)
                        title=move || {
                            if partial() {
                                t!("Nota parcial, con lo ingresado", "Partial grade, with what is entered")
                            } else {
                                t!("Nota final", "Final grade")
                            }
                        }
                    >
                        {display}
                    </span>
                }
                .into_any()
            }
        }
    };

    let rename = move |_| {
        draft.set(name());
        editing.set(true);
    };
    let id_move = id.clone();
    let row_id = id.clone();
    let delete = move |_| {
        let (id, name) = (id.clone(), name());
        let args = IdArgs { id: id.clone() };
        ctx.run("delete", args, move |ctx| {
            let toast = Toast::Deleted { id, name };
            ctx.toast.set(Some(toast.clone()));
            set_timeout(
                move || {
                    if ctx.toast.get_untracked() == Some(toast) {
                        ctx.toast.set(None);
                    }
                },
                Duration::from_secs(8),
            );
        });
    };
    let move_to = move |_| ctx.moving.set(Some((id_move.clone(), name())));
    let dimmed = move || item.with(|i| i.as_ref().is_some_and(|i| i.excluded));

    // Ordenar arrastrando (con «Mi orden»). Es solo para el mouse; en el teléfono están ↑ y ↓.
    let row_ref = NodeRef::<leptos::html::Li>::new();
    let row_id = StoredValue::new(row_id);
    let position = move |id: &str| {
        ctx.screen
            .with_untracked(|s| s.children.iter().position(|c| c.id == id))
    };
    let move_by = move |id: String, delta: i32| {
        ctx.run("shift", ShiftArgs { id, delta }, |_| {});
    };
    // Hacia dónde caería lo que se arrastra sobre esta fila (-1 arriba, 1 abajo).
    let over = RwSignal::new(0);
    let distance = move || {
        let from = ctx.dragging.get_untracked().and_then(|d| position(&d))?;
        let to = row_id.with_value(|id| position(id))?;
        Some(to as i32 - from as i32)
    };
    let drag_start = move |ev: leptos::ev::DragEvent| {
        ctx.dragging.set(Some(row_id.get_value()));
        if let Some(data) = ev.data_transfer() {
            data.set_effect_allowed("move");
            // Firefox solo arrastra si hay datos.
            let _ = data.set_data("text/plain", "");
            if let Some(row) = row_ref.get_untracked() {
                data.set_drag_image(&row, 12, 12);
            }
        }
    };
    let drag_over = move |ev: leptos::ev::DragEvent| {
        if let Some(delta) = distance() {
            ev.prevent_default();
            over.set(delta.signum());
        }
    };
    let drop_here = move |ev: leptos::ev::DragEvent| {
        over.set(0);
        if let Some(delta) = distance() {
            ev.prevent_default();
            if let (Some(id), true) = (ctx.dragging.get_untracked(), delta != 0) {
                move_by(id, delta);
            }
        }
        ctx.dragging.set(None);
    };
    let handle_key = move |ev: KeyboardEvent| {
        let delta = match ev.key().as_str() {
            "ArrowUp" => -1,
            "ArrowDown" => 1,
            _ => return,
        };
        ev.prevent_default();
        move_by(row_id.get_value(), delta);
    };

    // Los botones de acción quedan fuera del orden de Tab: Tab va de nota en nota.
    view! {
        <li
            class="row"
            node_ref=row_ref
            class:dimmed=dimmed
            class:dragged=move || ctx.dragging.with(|d| d.as_deref() == Some(row_id.get_value().as_str()))
            class:drop-above=move || { over.get() < 0 }
            class:drop-below=move || { over.get() > 0 }
            on:dragover=drag_over
            on:dragleave=move |_| over.set(0)
            on:drop=drop_here
        >
            <Show when=move || ctx.sort.get() == SortBy::Manual>
                <button
                    class="handle"
                    tabindex="-1"
                    draggable="true"
                    title=t!("Arrastra para ordenar", "Drag to reorder")
                    aria-label=t!("Arrastra para ordenar", "Drag to reorder")
                    on:dragstart=drag_start
                    on:dragend=move |_| ctx.dragging.set(None)
                    on:keydown=handle_key
                >
                    "⠿"
                </button>
            </Show>
            {name_view}
            {weight_view}
            {grade_view}
            <div class="actions">
                <button class="icon" tabindex="-1" title=t!("Renombrar u ordenar", "Rename or reorder") on:click=rename>
                    "✎"
                </button>
                <button class="icon" tabindex="-1" title=t!("Mover a otro lugar", "Move somewhere else") on:click=move_to>
                    "⇄"
                </button>
                <button class="icon" tabindex="-1" title=t!("Borrar", "Delete") on:click=delete>
                    "🗑"
                </button>
            </div>
        </li>
    }
}

/// Diálogo "Mover a…": lista el inicio y todo el árbol (salvo el propio nodo y lo de adentro).
/// Se mueve con todo lo que tiene adentro y queda al final del lugar elegido.
#[component]
fn MoveDialog() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let (id, name) = ctx.moving.get_untracked().unwrap_or_default();
    let destinations = RwSignal::new(None::<Vec<Destination>>);
    spawn_local({
        let id = id.clone();
        async move {
            match call::<_, Vec<Destination>>("destinations", &IdArgs { id }).await {
                Ok(list) => destinations.set(Some(list)),
                Err(e) => {
                    ctx.moving.set(None);
                    ctx.error(e);
                }
            }
        }
    });
    let close = move || ctx.moving.set(None);
    close_on_escape(close);
    let choose = move |parent: Option<String>| {
        close();
        let args = MoveArgs {
            id: id.clone(),
            parent,
        };
        ctx.run("move_to", args, |_| {});
    };

    view! {
        <div class="backdrop" on:click=move |_| close()>
            <section
                class="dialog"
                role="dialog"
                aria-label=t!("Mover a otro lugar", "Move somewhere else")
                on:click=|ev| ev.stop_propagation()
            >
                <h2>{tf!("Mover «{name}» a…", "Move “{name}” to…")}</h2>
                <p class="hint">{t!("Se mueve con todo lo que tiene adentro y queda al final.", "It moves with everything inside it and goes last.")}</p>
                <ul class="destinations">
                    {move || {
                        let Some(list) = destinations.get() else {
                            return view! { <li class="hint">{t!("Cargando…", "Loading…")}</li> }.into_any();
                        };
                        list.into_iter()
                            .map(|d| {
                                let choose = choose.clone();
                                let indent = format!("padding-left: {}px", 10 + d.depth * 18);
                                let parent = d.id.clone();
                                view! {
                                    <li>
                                        <button
                                            style=indent
                                            disabled=d.current
                                            on:click=move |_| choose(parent.clone())
                                        >
                                            {if d.id.is_none() { format!("⌂ {}", d.name) } else { d.name }}
                                            {d.current.then(|| view! { <span class="tag">{t!("(está aquí)", "(it is here)")}</span> })}
                                            {d
                                                .has_grade
                                                .then(|| {
                                                    view! {
                                                        <span class="tag" title=t!("Su nota dejará de contar: pasará a calcularse con lo de adentro", "Its grade will stop counting: it will be calculated from what is inside")>
                                                            {t!("(tiene nota)", "(has a grade)")}
                                                        </span>
                                                    }
                                                })}
                                        </button>
                                    </li>
                                }
                            })
                            .collect_view()
                            .into_any()
                    }}
                </ul>
                <div class="buttons">
                    <button class="chip" on:click=move |_| close()>{t!("Cancelar", "Cancel")}</button>
                </div>
            </section>
        </div>
    }
}

// ------------------------------------------------------------------ ajustes

/// Panel de ajustes del nodo actual: objetivo, promedio, escala y reglas opcionales.
#[component]
fn SettingsPanel() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let details = Memo::new(move |_| ctx.screen.with(|s| s.details.clone()));
    let has_children = Memo::new(move |_| ctx.screen.with(|s| !s.children.is_empty()));
    let get = move |f: fn(&Details) -> Option<f64>| {
        Signal::derive(move || details.with(|d| d.as_ref().and_then(f)))
    };

    let target = get(|d| d.target);
    let set_target = Callback::new(move |t| ctx.update_current(Change::Target(t)));
    let credits = get(|d| d.credits);
    let set_credits = Callback::new(move |c| ctx.update_current(Change::Credits(c)));
    let child_credits = move || {
        details
            .with(|d| d.as_ref().and_then(|d| d.child_credits))
            .map(|c| {
                tf!(
                    "Sin créditos propios: suma {} de lo de adentro.",
                    "No credits of its own: adds up {} from inside.",
                    format_number(c)
                )
            })
    };
    let has_parent = move || details.with(|d| d.as_ref().is_some_and(|d| d.has_parent));

    let mode = move || details.with(|d| d.as_ref().map_or(Mode::Simple, |d| d.mode));
    let mode_option = move |m: Mode, label: &'static str, hint: &'static str| {
        view! {
            <label class="option" title=hint>
                <input
                    type="radio"
                    name="mode"
                    prop:checked=move || mode() == m
                    on:change=move |_| ctx.update_current(Change::Mode(m))
                />
                {label}
            </label>
        }
    };

    let round = move || details.with(|d| d.as_ref().and_then(|d| d.round_result));

    view! {
        <section class="panel settings">
            <div class="field">
                <span class="label">{t!("Nota objetivo", "Target grade")}</span>
                <NumberField value=target on_set=set_target placeholder=t!("Sin objetivo", "No target") />
                <span class="hint">{t!("Calcula cuánto necesitas en lo que falta.", "Calculates what you need in what is left.")}</span>
            </div>

            <Show when=move || has_children.get()>
                <div class="field">
                    <span class="label">{t!("Promedio", "Average")}</span>
                    <div class="options">
                        {mode_option(Mode::Simple, t!("Simple", "Simple"), t!("Todas valen lo mismo", "All count the same"))}
                        {mode_option(Mode::Weighted, t!("Ponderado", "Weighted"), t!("Cada una con su %", "Each with its own %"))}
                        {mode_option(Mode::Credits, t!("Por créditos", "By credits"), t!("Según los créditos de cada una", "According to each one's credits"))}
                    </div>
                </div>
                <div class="field">
                    <span class="label">{t!("Redondear esta nota", "Round this grade")}</span>
                    <select on:change=move |ev| {
                        let value = match event_target_value(&ev).as_str() {
                            "yes" => Some(true),
                            "no" => Some(false),
                            _ => None,
                        };
                        ctx.update_current(Change::RoundResult(value));
                    }>
                        <option value="" selected=move || round().is_none()>
                            {t!("Automático", "Automatic")}
                        </option>
                        <option value="yes" selected=move || round() == Some(true)>
                            {t!("Sí", "Yes")}
                        </option>
                        <option value="no" selected=move || round() == Some(false)>
                            "No"
                        </option>
                    </select>
                    <span class="hint">
                        {t!("Automático: se redondea si tiene objetivo o si la escala dice «cada nivel».", "Automatic: rounded if it has a target or if the scale says “every level”.")}
                    </span>
                </div>
            </Show>

            <Show when=has_parent>
                <div class="field">
                    <span class="label">{t!("Créditos", "Credits")}</span>
                    <NumberField value=credits on_set=set_credits placeholder="—" />
                    <span class="hint">
                        {move || child_credits().unwrap_or_else(|| t!("Para promediar por créditos en el nivel de arriba.", "To average by credits in the level above.").to_owned())}
                    </span>
                </div>
            </Show>

            <ScaleEditor details />

            <details class="rules">
                <summary>{t!("Reglas opcionales", "Optional rules")}</summary>
                <RulesEditor details has_children />
            </details>
        </section>
    }
}

#[component]
fn ScaleEditor(details: Memo<Option<Details>>) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let own = move || details.with(|d| d.as_ref().is_some_and(|d| d.config.own));
    let settings = move || {
        details.with(|d| {
            d.as_ref()
                .map_or(ScaleSettings::SCALE_1_7, |d| d.config.settings)
        })
    };
    let origin = move || {
        details.with(|d| match d.as_ref() {
            Some(d) if d.config.own => t!(
                "Escala propia de este nivel.",
                "This level has its own scale."
            )
            .to_owned(),
            Some(d) => match &d.config.inherited_from {
                Some(name) => tf!("Heredada de {name}.", "Inherited from {name}."),
                None => t!("Escala por defecto.", "Default scale.").to_owned(),
            },
            None => String::new(),
        })
    };
    let summary = move || {
        let s = settings();
        let decimals = match s.decimals {
            1 => t!("1 decimal", "1 decimal").to_owned(),
            n => tf!("{n} decimales", "{n} decimals"),
        };
        tf!(
            "{} a {}, aprueba con {}, {}",
            "{} to {}, passes with {}, {}",
            format_grade(s.min, s.decimals),
            format_grade(s.max, s.decimals),
            format_grade(s.pass, s.decimals),
            decimals
        )
    };
    let set = move |s: ScaleSettings| ctx.update_current(Change::Config(Some(s)));
    let number = move |f: fn(&ScaleSettings) -> f64, apply: fn(&mut ScaleSettings, f64)| {
        let value = Signal::derive(move || Some(f(&settings())));
        let on_set = Callback::new(move |v: Option<f64>| {
            if let Some(v) = v {
                let mut s = settings();
                apply(&mut s, v);
                set(s);
            }
        });
        view! { <NumberField value on_set /> }
    };
    let flag = move |label: &'static str,
                     f: fn(&ScaleSettings) -> bool,
                     apply: fn(&mut ScaleSettings, bool)| {
        view! {
            <label class="option">
                <input
                    type="checkbox"
                    prop:checked=move || f(&settings())
                    on:change=move |ev| {
                        let mut s = settings();
                        apply(&mut s, event_target_checked(&ev));
                        set(s);
                    }
                />
                {label}
            </label>
        }
    };

    view! {
        <div class="field">
            <span class="label">{t!("Escala", "Scale")}</span>
            <span class="hint">{origin} " " {summary}</span>
            <label class="option">
                <input
                    type="checkbox"
                    prop:checked=own
                    on:change=move |ev| {
                        let change = if event_target_checked(&ev) { Some(settings()) } else { None };
                        ctx.update_current(Change::Config(change));
                    }
                />
                {t!("Usar una escala propia aquí (y en lo de adentro)", "Use a separate scale here (and inside)")}
            </label>
        </div>
        <Show when=own>
            <div class="scale">
                <div class="presets">
                    <button class="chip" on:click=move |_| set(ScaleSettings::SCALE_1_7)>
                        {t!("1,0 – 7,0", "1.0 – 7.0")}
                    </button>
                    <button class="chip" on:click=move |_| set(ScaleSettings::SCALE_0_100)>
                        "0 – 100"
                    </button>
                </div>
                <div class="grid">
                    <label>{t!("Mínima", "Lowest")} {number(|s| s.min, |s, v| s.min = v)}</label>
                    <label>{t!("Máxima", "Highest")} {number(|s| s.max, |s, v| s.max = v)}</label>
                    <label>{t!("Aprobación", "Passing")} {number(|s| s.pass, |s, v| s.pass = v)}</label>
                    <label>
                        {t!("Decimales", "Decimals")}
                        <select on:change=move |ev| {
                            if let Ok(d) = event_target_value(&ev).parse::<u8>() {
                                let mut s = settings();
                                s.decimals = d;
                                set(s);
                            }
                        }>
                            {(0u8..=3)
                                .map(|d| {
                                    view! {
                                        <option value=d.to_string() selected=move || settings().decimals == d>
                                            {d.to_string()}
                                        </option>
                                    }
                                })
                                .collect_view()}
                        </select>
                    </label>
                </div>
                {flag(t!("Truncar en vez de aproximar", "Truncate instead of rounding"), |s| s.truncate, |s, v| s.truncate = v)}
                {flag(t!("Redondear el promedio de cada nivel", "Round the average of every level"), |s| s.round_every_level, |s, v| s.round_every_level = v)}
                {flag(
                    t!("Al pasar a otra escala, hacer calzar la nota de aprobación", "When converting to another scale, match the passing grade"),
                    |s| s.by_pass,
                    |s, v| s.by_pass = v,
                )}
            </div>
        </Show>
    }
}

#[component]
fn RulesEditor(details: Memo<Option<Details>>, has_children: Memo<bool>) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let rules = move || details.with(|d| d.as_ref().map(|d| d.rules.clone()).unwrap_or_default());
    let set = move |r: RulesSettings| ctx.update_current(Change::Rules(r));
    let has_parent = move || details.with(|d| d.as_ref().is_some_and(|d| d.has_parent));
    let siblings =
        move || details.with(|d| d.as_ref().map(|d| d.siblings.clone()).unwrap_or_default());

    // Eliminar las peores (en el padre).
    let drop = Signal::derive(move || Some(f64::from(rules().drop_lowest)));
    let set_drop = Callback::new(move |v: Option<f64>| {
        let mut r = rules();
        r.drop_lowest = v.unwrap_or(0.0).max(0.0).round() as u32;
        set(r);
    });

    // Reemplazo.
    let replaces = move || rules().replaces;
    let toggle_replaces = move |on: bool| {
        let mut r = rules();
        r.replaces = on.then(ReplaceSettings::default);
        if on {
            r.exemption = None;
            r.factor = None;
        }
        set(r);
    };
    let edit_replaces = move |f: &dyn Fn(&mut ReplaceSettings)| {
        let mut r = rules();
        if let Some(rep) = r.replaces.as_mut() {
            f(rep);
            set(r);
        }
    };

    // Eximición.
    let exemption = move || rules().exemption;
    let toggle_exemption = move |on: bool| {
        let mut r = rules();
        r.exemption = on.then_some(ExemptionSettings {
            threshold: 5.5,
            keep_if_better: false,
        });
        if on {
            r.replaces = None;
            r.factor = None;
        }
        set(r);
    };
    let threshold = Signal::derive(move || exemption().map(|e| e.threshold));
    let set_threshold = Callback::new(move |v: Option<f64>| {
        let mut r = rules();
        if let (Some(e), Some(v)) = (r.exemption.as_mut(), v) {
            e.threshold = v;
            set(r);
        }
    });

    // Mínimo.
    let minimum = move || rules().minimum;
    let toggle_minimum = move |on: bool| {
        let mut r = rules();
        let pass = details.with(|d| d.as_ref().map_or(4.0, |d| d.config.settings.pass));
        r.minimum = on.then_some(MinimumSettings {
            grade: pass,
            cap: None,
        });
        set(r);
    };
    let min_grade = Signal::derive(move || minimum().map(|m| m.grade));
    let set_min_grade = Callback::new(move |v: Option<f64>| {
        let mut r = rules();
        if let (Some(m), Some(v)) = (r.minimum.as_mut(), v) {
            m.grade = v;
            set(r);
        }
    });
    let min_cap = Signal::derive(move || minimum().and_then(|m| m.cap));
    let set_min_cap = Callback::new(move |v: Option<f64>| {
        let mut r = rules();
        if let Some(m) = r.minimum.as_mut() {
            m.cap = v;
            set(r);
        }
    });

    // Factor (por ejemplo, el laboratorio multiplica la nota de arriba).
    let factor = move || rules().factor;
    let toggle_factor = move |on: bool| {
        let mut r = rules();
        r.factor = on.then(FactorSettings::default);
        if on {
            r.replaces = None;
            r.exemption = None;
        }
        set(r);
    };
    let edit_factor = move |f: fn(&mut FactorSettings, Option<f64>)| {
        Callback::new(move |v: Option<f64>| {
            let mut r = rules();
            if let Some(fs) = r.factor.as_mut() {
                f(fs, v);
                set(r);
            }
        })
    };
    let factor_min = Signal::derive(move || factor().map(|f| f.min));
    let set_factor_min = edit_factor(|f, v| f.min = v.unwrap_or(f.min));
    let factor_max = Signal::derive(move || factor().map(|f| f.max));
    let set_factor_max = edit_factor(|f, v| f.max = v.unwrap_or(f.max));
    let factor_neutral = Signal::derive(move || factor().and_then(|f| f.neutral));
    let set_factor_neutral = edit_factor(|f, v| f.neutral = v);

    view! {
        <p class="hint">{t!("Todas vienen apagadas. Actívalas solo si tu ramo las usa.", "All are off by default. Turn them on only if your course uses them.")}</p>
        <Show when=move || has_children.get()>
            <div class="field">
                <span class="label">{t!("Eliminar las peores notas", "Drop the lowest grades")}</span>
                <NumberField value=drop on_set=set_drop placeholder="0" />
                <span class="hint">{t!("Cuántas de las notas más bajas de aquí adentro no cuentan.", "How many of the lowest grades in here do not count.")}</span>
            </div>
        </Show>
        <Show
            when=has_parent
            fallback=|| view! { <p class="hint">{t!("Las demás reglas se ponen en una evaluación (ábrela y vuelve aquí).", "The other rules are set on an assessment (open it and come back here).")}</p> }
        >
            <div class="rule">
                <label class="option">
                    <input
                        type="checkbox"
                        prop:checked=move || replaces().is_some()
                        on:change=move |ev| toggle_replaces(event_target_checked(&ev))
                    />
                    {t!("Esta nota reemplaza a otra (examen, recuperativa)", "This grade replaces another (final exam, make-up exam)")}
                </label>
                <Show when=move || replaces().is_some()>
                    <div class="sub">
                        <label>
                            {t!("Reemplaza a ", "Replaces ")}
                            <select on:change=move |ev| {
                                let value = event_target_value(&ev);
                                edit_replaces(&|rep| rep.target = (!value.is_empty()).then(|| value.clone()));
                            }>
                                <option value="" selected=move || replaces().is_some_and(|r| r.target.is_none())>
                                    {t!("la peor nota", "the lowest grade")}
                                </option>
                                {move || {
                                    let current = replaces().and_then(|r| r.target);
                                    siblings()
                                        .into_iter()
                                        .map(|s| {
                                            let selected = current.as_deref() == Some(s.id.as_str());
                                            view! { <option value=s.id selected=selected>{s.name}</option> }
                                        })
                                        .collect_view()
                                }}
                            </select>
                        </label>
                        <label class="option">
                            <input
                                type="checkbox"
                                prop:checked=move || replaces().is_some_and(|r| r.only_if_better)
                                on:change=move |ev| {
                                    let on = event_target_checked(&ev);
                                    edit_replaces(&|rep| rep.only_if_better = on);
                                }
                            />
                            {t!("Solo si mejora", "Only if it improves")}
                        </label>
                        <label class="option">
                            <input
                                type="checkbox"
                                prop:checked=move || replaces().is_some_and(|r| r.counts_itself)
                                on:change=move |ev| {
                                    let on = event_target_checked(&ev);
                                    edit_replaces(&|rep| rep.counts_itself = on);
                                }
                            />
                            {t!("Cuenta también como una nota más", "Also counts as a grade of its own")}
                        </label>
                    </div>
                </Show>
            </div>

            <div class="rule">
                <label class="option">
                    <input
                        type="checkbox"
                        prop:checked=move || exemption().is_some()
                        on:change=move |ev| toggle_exemption(event_target_checked(&ev))
                    />
                    {t!("Eximible: no se rinde si el promedio de lo demás alcanza", "Exemptible: not taken if the average of the rest is enough")}
                </label>
                <Show when=move || exemption().is_some()>
                    <div class="sub">
                        <label>
                            {t!("Se exime desde ", "Exempt from ")}
                            <NumberField value=threshold on_set=set_threshold />
                        </label>
                        <label class="option">
                            <input
                                type="checkbox"
                                prop:checked=move || exemption().is_some_and(|e| e.keep_if_better)
                                on:change=move |ev| {
                                    let mut r = rules();
                                    if let Some(e) = r.exemption.as_mut() {
                                        e.keep_if_better = event_target_checked(&ev);
                                        set(r);
                                    }
                                }
                            />
                            {t!("Si igual se rinde y sube el promedio, contarla", "If taken anyway and it raises the average, count it")}
                        </label>
                    </div>
                </Show>
            </div>

            <div class="rule">
                <label class="option">
                    <input
                        type="checkbox"
                        prop:checked=move || minimum().is_some()
                        on:change=move |ev| toggle_minimum(event_target_checked(&ev))
                    />
                    {t!("Nota mínima para aprobar el nivel de arriba", "Minimum grade to pass the level above")}
                </label>
                <Show when=move || minimum().is_some()>
                    <div class="sub">
                        <label>
                            {t!("Mínimo ", "Minimum ")}
                            <NumberField value=min_grade on_set=set_min_grade />
                        </label>
                        <label>
                            {t!("Si no se cumple, la nota de arriba queda en a lo más ", "If not met, the grade above is capped at ")}
                            <NumberField value=min_cap on_set=set_min_cap placeholder=t!("sin tope", "no cap") />
                        </label>
                    </div>
                </Show>
            </div>

            <div class="rule">
                <label class="option">
                    <input
                        type="checkbox"
                        prop:checked=move || factor().is_some()
                        on:change=move |ev| toggle_factor(event_target_checked(&ev))
                    />
                    {t!("Multiplica la nota de arriba (factor, por ejemplo el laboratorio)", "Multiplies the grade above (factor, for example the lab)")}
                </label>
                <Show when=move || factor().is_some()>
                    <div class="sub">
                        <p class="hint">
                            {t!("No entra al promedio: su nota da un factor que multiplica la nota de arriba (puede subirla o bajarla). La nota mínima de la escala da el primer factor y la máxima el segundo; entre medio, proporcional.", "It is not averaged: its grade gives a factor that multiplies the grade above (it can raise or lower it). The lowest grade on the scale gives the first factor and the highest the second; in between, proportional.")}
                        </p>
                        <label>
                            {t!("Factor con la nota mínima ", "Factor with the lowest grade ")}
                            <NumberField value=factor_min on_set=set_factor_min />
                        </label>
                        <label>
                            {t!("Factor con la nota máxima ", "Factor with the highest grade ")}
                            <NumberField value=factor_max on_set=set_factor_max />
                        </label>
                        <label>
                            {t!("Nota que deja el factor en 1 ", "Grade that makes the factor 1 ")}
                            <NumberField value=factor_neutral on_set=set_factor_neutral placeholder=t!("opcional", "optional") />
                        </label>
                    </div>
                </Show>
            </div>
        </Show>
    }
}

// ------------------------------------------------------------------ agregar y avisos

#[component]
fn AddForm() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let name = RwSignal::new(String::new());
    let add = move || {
        let text = name.get_untracked();
        if text.trim().is_empty() {
            return;
        }
        name.set(String::new());
        let parent = ctx.current_id();
        ctx.run("create", CreateArgs { parent, name: text }, |_| {});
    };
    let placeholder = move || {
        if ctx.screen.with(|s| s.path.is_empty()) {
            t!("Nueva carrera, año o ramo…", "New degree, year or course…")
        } else {
            t!("Nueva evaluación o sección…", "New assessment or section…")
        }
    };
    view! {
        <div class="add">
            <input
                class="text"
                placeholder=placeholder
                prop:value=move || name.get()
                on:input=move |ev| name.set(event_target_value(&ev))
                on:keydown=move |ev: KeyboardEvent| {
                    if ev.key() == "Enter" {
                        add()
                    }
                }
            />
            <button class="primary" on:click=move |_| add()>
                {t!("Agregar", "Add")}
            </button>
        </div>
    }
}

#[component]
fn ToastView() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    move || {
        ctx.toast.get().map(|toast| match toast {
            Toast::Error(message) => view! {
                <div class="toast error" role="alert">
                    <span>{message}</span>
                    <button on:click=move |_| ctx.toast.set(None)>{t!("Cerrar", "Close")}</button>
                </div>
            }
            .into_any(),
            Toast::Deleted { id, name } => view! {
                <div class="toast" role="status">
                    <span>{tf!("Se borró «{name}».", "“{name}” was deleted.")}</span>
                    <button on:click=move |_| {
                        ctx.toast.set(None);
                        ctx.run("restore", IdArgs { id: id.clone() }, |_| {});
                    }>{t!("Deshacer", "Undo")}</button>
                </div>
            }
            .into_any(),
        })
    }
}
