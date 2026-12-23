//! Lo que rodea a la lista: preferencias guardadas, barra superior, panel de navegación y las
//! opciones de orden y vista.

use std::collections::{HashMap, HashSet};

use leptos::prelude::*;
use leptos::task::spawn_local;
use notable_api::{OutlineItem, SortBy, fold};
use notable_i18n::{Lang, lang, set_lang, t, tf};
use serde::Serialize;
use serde::de::IgnoredAny;

use crate::{Ctx, call, storage};

/// Desde este ancho el panel de navegación queda fijo al lado; con menos, se abre encima.
const NAV_WIDTH: f64 = 1000.0;
/// Desde este ancho los ajustes quedan fijos a la derecha.
const DOCK_WIDTH: f64 = 1180.0;

// ------------------------------------------------------------------ preferencias

pub fn load(key: &str) -> Option<String> {
    storage()?.get_item(key).ok().flatten()
}

pub fn save(key: &str, value: &str) {
    if let Some(s) = storage() {
        let _ = s.set_item(key, value);
    }
}

fn window_width() -> f64 {
    window()
        .inner_width()
        .ok()
        .and_then(|w| w.as_f64())
        .unwrap_or(0.0)
}

pub fn nav_fits() -> bool {
    window_width() >= NAV_WIDTH
}

pub fn dock_fits() -> bool {
    window_width() >= DOCK_WIDTH
}

/// Un panel empieza abierto si cabe al lado y el usuario no lo cerró.
pub fn starts_open(key: &str, fits: bool) -> bool {
    fits && load(key).as_deref() != Some("closed")
}

/// Abre o cierra un panel; si está fijo al lado, se recuerda para la próxima vez.
pub fn toggle_panel(open: RwSignal<bool>, key: &str, fits: bool) {
    open.update(|o| *o = !*o);
    if fits {
        let state = if open.get_untracked() {
            "open"
        } else {
            "closed"
        };
        save(key, state);
    }
}

/// Al agrandar o achicar la ventana, los paneles se acomodan solos.
pub fn follow_window_size(ctx: Ctx) {
    let fits = StoredValue::new((nav_fits(), dock_fits()));
    let _ = window_event_listener(leptos::ev::resize, move |_| {
        let (nav, dock) = (nav_fits(), dock_fits());
        let (nav_before, dock_before) = fits.get_value();
        fits.set_value((nav, dock));
        if nav != nav_before {
            ctx.nav.set(starts_open("nav", nav));
        }
        if dock != dock_before {
            ctx.settings.set(starts_open("settings", dock));
        }
    });
}

// ------------------------------------------------------------------ idioma

#[derive(Serialize)]
struct LangArgs {
    lang: &'static str,
}

fn mark_language(lang: Lang) {
    set_lang(lang);
    if let Some(root) = document().document_element() {
        let _ = root.set_attribute("lang", lang.code());
    }
}

/// El idioma elegido o, la primera vez, el del dispositivo (inglés si no es español).
pub fn start_language() -> Lang {
    let lang = load("lang")
        .and_then(|code| Lang::from_code(&code))
        .unwrap_or_else(|| {
            let device = window().navigator().language().unwrap_or_default();
            Lang::from_code(&device).unwrap_or(Lang::En)
        });
    mark_language(lang);
    lang
}

/// Le avisa a la app en qué idioma escribir sus mensajes y pide todo de nuevo.
pub fn send_language(ctx: Ctx) {
    spawn_local(async move {
        let args = LangArgs {
            lang: lang().code(),
        };
        if let Err(e) = call::<_, IgnoredAny>("set_language", &args).await {
            ctx.error(e);
        }
        ctx.reload();
        ctx.poll_account();
    });
}

#[component]
pub fn LanguageSelect() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let choose = move |ev| {
        let Some(lang) = Lang::from_code(&event_target_value(&ev)) else {
            return;
        };
        save("lang", lang.code());
        mark_language(lang);
        ctx.toast.set(None);
        // Vuelve a dibujar toda la interfaz con los textos nuevos.
        ctx.lang.set(lang);
        send_language(ctx);
    };
    view! {
        <select class="language" title="Idioma / Language" aria-label="Idioma / Language" on:change=choose>
            <option value="es" selected=lang() == Lang::Es>"Español"</option>
            <option value="en" selected=lang() == Lang::En>"English"</option>
        </select>
    }
}

// ------------------------------------------------------------------ navegación

#[component]
pub fn NavButton() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let label = t!("Mostrar u ocultar la navegación", "Show or hide navigation");
    view! {
        <button
            class="icon nav-button"
            title=label
            aria-label=label
            aria-expanded=move || ctx.nav.get().to_string()
            on:click=move |_| toggle_panel(ctx.nav, "nav", nav_fits())
        >
            "☰"
        </button>
    }
}

/// Una fila del panel de navegación; al buscar, `parent` dice dónde está.
#[derive(Clone, PartialEq, Eq, Hash)]
struct NavRow {
    item: OutlineItem,
    parent: Option<String>,
}

/// Panel con todo el árbol, para saltar a cualquier parte, y su buscador.
#[component]
pub fn Sidebar() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let query = RwSignal::new(String::new());
    let outline = Memo::new(move |_| ctx.screen.with(|s| s.outline.clone()));
    let path = Memo::new(move |_| {
        ctx.screen
            .with(|s| s.path.iter().map(|c| c.id.clone()).collect::<HashSet<_>>())
    });
    // Lo que se está viendo aparece desplegado, salvo que se haya abierto o cerrado a mano.
    let is_open = move |id: &str| {
        ctx.nav_toggled
            .with(|t| t.get(id).copied())
            .unwrap_or_else(|| path.with(|p| p.contains(id)))
    };
    let searching = move || !query.with(|q| q.trim().is_empty());

    let rows = move || {
        let wanted = fold(query.get().trim());
        outline.with(|outline| {
            let mut rows = Vec::new();
            if wanted.is_empty() {
                let mut closed_at = None::<usize>;
                for item in outline {
                    if closed_at.is_some_and(|depth| item.depth > depth) {
                        continue;
                    }
                    closed_at = (!is_open(&item.id)).then_some(item.depth);
                    rows.push(NavRow {
                        item: item.clone(),
                        parent: None,
                    });
                }
            } else {
                let mut above: Vec<&str> = Vec::new();
                for item in outline {
                    above.truncate(item.depth);
                    if fold(&item.name).contains(&wanted) {
                        rows.push(NavRow {
                            item: item.clone(),
                            parent: Some(above.join(" › ")),
                        });
                    }
                    above.push(&item.name);
                }
            }
            rows
        })
    };
    let nothing = move || searching() && rows().is_empty();

    view! {
        <div class="nav-shade" on:click=move |_| ctx.nav.set(false)></div>
        <nav class="sidebar" aria-label=t!("Navegación", "Navigation")>
            <input
                class="text search"
                type="search"
                placeholder=t!("Buscar…", "Search…")
                aria-label=t!("Buscar", "Search")
                prop:value=move || query.get()
                on:input=move |ev| query.set(event_target_value(&ev))
            />
            <button
                class="nav-home"
                class:here=move || ctx.view.with(Option::is_none)
                on:click=move |_| ctx.go(None)
            >
                {t!("⌂ Inicio", "⌂ Home")}
            </button>
            <ul>
                <For each=rows key=|row| row.clone() children=move |row| {
                    let NavRow { item, parent } = row;
                    let indent = if parent.is_some() { 0 } else { item.depth * 14 };
                    let (id_here, id_go) = (item.id.clone(), item.id.clone());
                    let (id_open, id_toggle) = (item.id.clone(), item.id.clone());
                    let expandable = item.has_children && parent.is_none();
                    let toggle = move |_| {
                        let open = is_open(&id_toggle);
                        ctx.nav_toggled.update(|t| {
                            t.insert(id_toggle.clone(), !open);
                        });
                    };
                    let grade_class = match item.passed {
                        Some(true) => "nav-grade pass",
                        Some(false) => "nav-grade fail",
                        None => "nav-grade",
                    };
                    let title = item.name.clone();
                    view! {
                        <li
                            class="nav-row"
                            class:here=move || ctx.view.with(|v| v.as_deref() == Some(id_here.as_str()))
                            style=format!("padding-left: {indent}px")
                        >
                            {if expandable {
                                view! {
                                    <button
                                        class="nav-toggle"
                                        aria-label=t!("Desplegar o plegar", "Expand or collapse")
                                        on:click=toggle
                                    >
                                        {move || if is_open(&id_open) { "▾" } else { "▸" }}
                                    </button>
                                }.into_any()
                            } else {
                                view! { <span class="nav-toggle"></span> }.into_any()
                            }}
                            <button class="nav-name" title=title on:click=move |_| ctx.go(Some(id_go.clone()))>
                                <span class="nav-text">
                                    {item.name}
                                    {parent.filter(|p| !p.is_empty()).map(|p| view! { <small>{p}</small> })}
                                </span>
                                <span class=grade_class>{item.display}</span>
                            </button>
                        </li>
                    }
                } />
            </ul>
            <Show when=nothing>
                <p class="hint">{t!("No hay nada con ese nombre.", "Nothing matches that name.")}</p>
            </Show>
        </nav>
    }
}

/// Lo que se abrió o cerró a mano en el panel de navegación.
pub type Toggled = HashMap<String, bool>;

// ------------------------------------------------------------------ orden y vista

fn sort_label(by: SortBy) -> &'static str {
    match by {
        SortBy::Manual => t!("Mi orden", "My order"),
        SortBy::Name => t!("Nombre", "Name"),
        SortBy::Highest => t!("Nota más alta", "Highest grade"),
        SortBy::Lowest => t!("Nota más baja", "Lowest grade"),
        SortBy::Weight => t!("Mayor peso", "Highest weight"),
        SortBy::Pending => t!("Pendientes primero", "Pending first"),
    }
}

/// Barra sobre la lista: avance, orden y vista de lista o tarjetas.
#[component]
pub fn ListBar() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let progress = Memo::new(move |_| {
        ctx.screen.with(|s| {
            let done = s.children.iter().filter(|c| c.complete).count();
            (done, s.children.len())
        })
    });
    let text = move || {
        let (done, total) = progress.get();
        tf!("{done} de {total} completas", "{done} of {total} complete")
    };
    let choose = move |ev| {
        let by = SortBy::from_code(&event_target_value(&ev));
        save("sort", by.code());
        ctx.sort.set(by);
    };
    let view_button = move |cards: bool, icon: &'static str, label: &'static str| {
        view! {
            <button
                class="segment"
                class:on=move || ctx.cards() == cards
                title=label
                aria-label=label
                aria-pressed=move || (ctx.cards() == cards).to_string()
                on:click=move |_| ctx.set_cards(cards)
            >
                {icon}
            </button>
        }
    };
    view! {
        <Show when=move || { progress.get().1 > 0 }>
            <div class="list-bar">
                <div class="progress">
                    <progress
                        max=move || progress.get().1.to_string()
                        prop:value=move || progress.get().0 as f64
                        aria-label=t!("Avance", "Progress")
                    ></progress>
                    <span>{text}</span>
                </div>
                <label class="sort">
                    <span>{t!("Ordenar por", "Sort by")}</span>
                    <select on:change=choose>
                        {SortBy::ALL
                            .into_iter()
                            .map(|by| {
                                view! {
                                    <option value=by.code() selected=move || ctx.sort.get() == by>
                                        {sort_label(by)}
                                    </option>
                                }
                            })
                            .collect_view()}
                    </select>
                </label>
                <div class="segments">
                    {view_button(false, "☰", t!("Ver como lista", "View as list"))}
                    {view_button(true, "▦", t!("Ver como tarjetas", "View as cards"))}
                </div>
            </div>
        </Show>
    }
}
