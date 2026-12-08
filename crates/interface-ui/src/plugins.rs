//! The Plugins page: what is installed here, then what the Workshop's sources offer, as
//! the core reads their signed lists (`Store: List`). An interface may read the Workshop
//! but not install from it, so installing and switching on lead to the native window.

use std::{cell::RefCell, collections::HashMap};

use leptos::{prelude::*, task::spawn_local};
use serde_json::{Value, json};

use crate::{
    data::{Listing, Plugin},
    host,
    icons::icon,
    motion::Appear,
    sheets::use_native,
    state::{App, app},
};

/// The Workshop's own page, for browsing it in the user's browser.
const WORKSHOP: &str = "https://drobov1tya.github.io/duskcode-workshop/";
/// How many items a shelf shows before "Show all".
const SHELF: usize = 6;
/// How many installed plugins show before "Show all".
const MINE: usize = 4;

thread_local! {
    /// Covers already read, by source and name: an address to draw each from.
    static COVERS: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// The tabs over the list, each with the kinds it shows.
const TABS: [(&str, &[&str]); 5] = [
    ("All", &[]),
    ("Plugins", &["plugin"]),
    ("Skills", &["skill", "pack"]),
    ("Agents", &["agent"]),
    ("Connectors", &["connector"]),
];

const ORDERS: [(&str, &str); 4] = [
    ("trust", "Most trusted"),
    ("newest", "Newest"),
    ("updated", "Recently updated"),
    ("installs", "Most installed"),
];

/// What the page read from the core.
#[derive(Clone, Default)]
struct Read {
    listings: Vec<Listing>,
    newest: Vec<usize>,
    updated: Vec<usize>,
    failed: Vec<String>,
}

fn read(app: App, order: &'static str, into: RwSignal<Option<Result<Read, String>>>) {
    spawn_local(async move {
        let list =
            json!({ "Store": { "List": { "order": order, "category": null, "kinds": [] } } });
        let answer = host::request_for(list, "Store").await.map(|store| {
            let indices = |name: &str| -> Vec<usize> {
                serde_json::from_value(store["picks"][name].clone()).unwrap_or_default()
            };
            Read {
                listings: serde_json::from_value(store["listings"].clone()).unwrap_or_default(),
                newest: indices("newest"),
                updated: indices("updated"),
                failed: store["failed"]
                    .as_array()
                    .map(|failed| {
                        failed
                            .iter()
                            .map(|failure| {
                                format!(
                                    "{}: {}",
                                    failure["source"].as_str().unwrap_or_default(),
                                    failure["error"].as_str().unwrap_or_default()
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            }
        });
        if let Err(error) = &answer {
            app.fail(error.clone());
        }
        into.set(Some(answer));
    });
}

/// Draws the cover of a listing once it is read; a letter until then or without one.
fn cover(listing: &Listing) -> impl IntoView + use<> {
    let key = format!("{}/{}", listing.source, listing.name);
    let letter = listing
        .name
        .chars()
        .next()
        .unwrap_or('?')
        .to_ascii_uppercase()
        .to_string();
    let shown = RwSignal::new(COVERS.with(|covers| covers.borrow().get(&key).cloned()));
    if shown.get_untracked().is_none() && listing.cover.is_some() {
        let (source, name) = (listing.source.clone(), listing.name.clone());
        spawn_local(async move {
            let ask = json!({ "Store": { "Cover": { "source": source, "name": name } } });
            if let Ok(media) = host::request_for(ask, "Media").await {
                let address = picture(&media);
                COVERS.with(|covers| covers.borrow_mut().insert(key, address.clone()));
                let _ = shown.try_set(Some(address));
            }
        });
    }
    view! {
        <span class="tile">
            {move || match shown.get() {
                Some(address) => view! { <img src=address alt=""/> }.into_any(),
                None => view! { <span class="tile-letter">{letter.clone()}</span> }.into_any(),
            }}
        </span>
    }
}

/// A picture of the store's, as an address to draw it from.
fn picture(media: &Value) -> String {
    let Ok(binary) = window().atob(media["base64"].as_str().unwrap_or_default()) else {
        return String::new();
    };
    let bytes: Vec<u8> = binary.chars().map(|c| c as u8).collect();
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes.as_slice()));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(media["mime"].as_str().unwrap_or("image/png"));
    web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)
        .and_then(|blob| web_sys::Url::create_object_url_with_blob(&blob))
        .unwrap_or_default()
}

fn open_page(url: String) {
    spawn_local(async move {
        let _ = host::host(json!({ "op": "open_link", "url": url })).await;
    });
}

/// A plugin installed here, as the list of yours shows it.
#[derive(Clone)]
struct Mine {
    name: String,
    title: String,
    kind: &'static str,
    /// Where it came from and how it stands, in a line.
    line: String,
    bad: bool,
    listing: Option<Listing>,
}

fn mine(plugins: &[Plugin], listings: &[Listing]) -> Vec<Mine> {
    let mut mine: Vec<Mine> = plugins
        .iter()
        .map(|plugin| {
            let listing = listings
                .iter()
                .find(|listing| listing.name == plugin.name && listing.installed.is_some())
                .cloned();
            let standing = match (&plugin.problem, plugin.enabled) {
                (Some(problem), _) => problem.clone(),
                (None, true) => "On".to_owned(),
                (None, false) => "Off".to_owned(),
            };
            let source = match &listing {
                Some(listing) if listing.source == "official" => "Workshop".to_owned(),
                Some(listing) if listing.source == "local" => "Local".to_owned(),
                Some(listing) => listing.source.clone(),
                None => "Local".to_owned(),
            };
            let kind = if plugin.parts.iter().any(|part| part == "interface") {
                "Interface"
            } else {
                "Plugin"
            };
            Mine {
                name: plugin.name.clone(),
                title: plugin.title.clone().unwrap_or_else(|| plugin.name.clone()),
                kind,
                line: format!("{source} · {} · {standing}", plugin.version),
                bad: plugin.problem.is_some(),
                listing,
            }
        })
        .collect();
    // Skills, packs, agents and connectors installed from the store.
    for listing in listings {
        if listing.installed.is_some() && listing.kind != "plugin" {
            mine.push(Mine {
                name: listing.name.clone(),
                title: listing.name.clone(),
                kind: listing.kind_title(),
                line: format!(
                    "{} · {}",
                    if listing.source == "official" {
                        "Workshop"
                    } else {
                        &listing.source
                    },
                    listing.installed.clone().unwrap_or_default()
                ),
                bad: false,
                listing: Some(listing.clone()),
            });
        }
    }
    mine
}

#[component]
pub fn PluginsPage() -> impl IntoView {
    let app = app();
    let order = RwSignal::new("trust");
    let listed = RwSignal::new(None::<Result<Read, String>>);
    let search = RwSignal::new(String::new());
    let tab = RwSignal::new(0usize);
    // A shelf shown whole, by its title; none shows every shelf.
    let whole = RwSignal::new(None::<String>);
    let detail = RwSignal::new(None::<Listing>);
    let row_menu = RwSignal::new(None::<String>);
    read(app, order.get_untracked(), listed);

    let wanted = move |listing: &Listing| {
        let kinds = TABS[tab.get()].1;
        let text = search.get().trim().to_lowercase();
        (kinds.is_empty() || kinds.contains(&listing.kind.as_str()))
            && (text.is_empty()
                || listing.name.to_lowercase().contains(&text)
                || listing.description.to_lowercase().contains(&text)
                || listing.author.to_lowercase().contains(&text))
    };

    let card = move |listing: Listing| {
        let opened = listing.clone();
        view! {
            <button class="store-card" on:click=move |_| detail.set(Some(opened.clone()))>
                {cover(&listing)}
                <span class="store-text">
                    <span class="store-name">
                        <span>{listing.name.clone()}</span>
                        {listing.vouched().then(|| view! { <span class="verified" title="Checked and signed for the Workshop">{icon("verified")}</span> })}
                    </span>
                    <span class="store-about">{listing.description.clone()}</span>
                    <span class="store-meta">
                        {listing.kind_title()}
                        {(!listing.author.is_empty()).then(|| format!(" · By {}", listing.author))}
                    </span>
                </span>
            </button>
        }
    };

    let shelf = move |title: String, items: Vec<Listing>| {
        let all = whole.with(|whole| whole.as_deref() == Some(title.as_str()));
        let more = items.len() > SHELF;
        let shown = if all { items.len() } else { SHELF };
        let toggled = title.clone();
        view! {
            <section class="store-shelf">
                <div class="section-head">
                    <h2>{title.clone()}</h2>
                    {(more || all).then(|| view! {
                        <button class="show-all" on:click=move |_| whole.update(|whole| {
                            *whole = if whole.as_deref() == Some(toggled.as_str()) { None } else { Some(toggled.clone()) };
                        })>
                            {if all { "Show fewer" } else { "Show all" }}{icon("arrow")}
                        </button>
                    })}
                </div>
                <div class="store-grid">
                    {items.into_iter().take(shown).map(card).collect_view()}
                </div>
            </section>
        }
    };

    let shelves = move || {
        match listed.get() {
        None => view! {
            <div class="store-grid loading">
                {(0..6).map(|_| view! { <div class="store-card placeholder"><span class="tile"></span><span class="store-text"><span class="bar-line"></span><span class="bar-line short"></span></span></div> }).collect_view()}
            </div>
        }
        .into_any(),
        Some(Err(error)) => view! {
            <p class="hint">{format!("The Workshop could not be read: {error}")}</p>
        }
        .into_any(),
        Some(Ok(read)) => {
            let pick = |indices: &[usize]| -> Vec<Listing> {
                indices
                    .iter()
                    .filter_map(|at| read.listings.get(*at))
                    .filter(|listing| wanted(listing))
                    .cloned()
                    .collect()
            };
            let everything: Vec<Listing> = read.listings.iter().filter(|listing| wanted(listing)).cloned().collect();
            let browsing = tab.get() == 0 && search.with(|text| text.trim().is_empty()) && whole.with(Option::is_none);
            let mut shelves = Vec::new();
            if browsing {
                let mut installed: Vec<Listing> = everything.iter().filter(|listing| listing.installs.is_some()).cloned().collect();
                installed.sort_by_key(|listing| std::cmp::Reverse(listing.installs));
                for (title, items) in [
                    ("Most used", installed),
                    ("New in the Workshop", pick(&read.newest)),
                    ("Recently updated", pick(&read.updated)),
                ] {
                    if !items.is_empty() {
                        shelves.push((title.to_owned(), items));
                    }
                }
            }
            let title = match whole.get() {
                Some(title) if title != "Everything" => title,
                _ => {
                    if browsing { "Everything" } else { TABS[tab.get()].0 }.to_owned()
                }
            };
            let chosen = whole.get();
            if let Some(chosen) = chosen.filter(|chosen| chosen != "Everything") {
                shelves.retain(|(title, _)| *title == chosen);
                if shelves.is_empty() {
                    // The shelf picked was one of the browsing ones: show it again whole.
                    let items = match chosen.as_str() {
                        "New in the Workshop" => pick(&read.newest),
                        "Recently updated" => pick(&read.updated),
                        _ => {
                            let mut installed: Vec<Listing> = everything.iter().filter(|listing| listing.installs.is_some()).cloned().collect();
                            installed.sort_by_key(|listing| std::cmp::Reverse(listing.installs));
                            installed
                        }
                    };
                    shelves.push((chosen, items));
                }
            } else {
                shelves.push((title, everything));
            }
            view! {
                {(!read.failed.is_empty()).then(|| view! { <p class="hint">{format!("Not read: {}", read.failed.join("; "))}</p> })}
                {shelves.into_iter().map(|(title, items)| {
                    if items.is_empty() {
                        view! { <section class="store-shelf"><div class="section-head"><h2>{title}</h2></div><p class="hint">"Nothing here matches."</p></section> }.into_any()
                    } else {
                        shelf(title, items).into_any()
                    }
                }).collect_view()}
            }
            .into_any()
        }
    }
    };

    let yours = move || {
        let listings = listed.with(|listed| match listed {
            Some(Ok(read)) => read.listings.clone(),
            _ => Vec::new(),
        });
        let mut all = app.status.with(|status| mine(&status.plugins, &listings));
        let text = search.get().trim().to_lowercase();
        all.retain(|item| {
            text.is_empty()
                || item.title.to_lowercase().contains(&text)
                || item.name.to_lowercase().contains(&text)
        });
        let whole_list = whole.with(|whole| whole.as_deref() == Some("Your plugins"));
        let rest: Vec<String> = all
            .iter()
            .skip(MINE)
            .map(|item| item.title.clone())
            .collect();
        let shown: Vec<Mine> = all
            .into_iter()
            .take(if whole_list { usize::MAX } else { MINE })
            .collect();
        view! {
            <section class="store-shelf">
                <div class="section-head">
                    <h2>"Your plugins"</h2>
                    {(!rest.is_empty() || whole_list).then(|| view! {
                        <button class="show-all" on:click=move |_| whole.update(|whole| {
                            *whole = if whole.as_deref() == Some("Your plugins") { None } else { Some("Your plugins".to_owned()) };
                        })>
                            {if whole_list { "Show fewer" } else { "Show all" }}{icon("arrow")}
                        </button>
                    })}
                </div>
                {shown.is_empty().then(|| view! { <p class="hint">"Nothing is installed yet."</p> })}
                {shown.into_iter().map(|item| {
                    let Mine { name, title, kind, line, bad, listing } = item;
                    let (menu_name, open_name) = (name.clone(), name.clone());
                    let homepage = listing.as_ref().and_then(|listing| listing.homepage.clone());
                    let letter = title.chars().next().unwrap_or('?').to_ascii_uppercase().to_string();
                    let vouched = listing.as_ref().is_some_and(Listing::vouched);
                    view! {
                        <div class="mine-row">
                            {match &listing {
                                Some(listing) => cover(listing).into_any(),
                                None => view! { <span class="tile"><span class="tile-letter">{letter}</span></span> }.into_any(),
                            }}
                            <span class="store-text">
                                <span class="store-name">
                                    <span>{title}</span>
                                    {vouched.then(|| view! { <span class="verified">{icon("verified")}</span> })}
                                </span>
                                <span class="store-meta">
                                    <span class="badge">{kind}</span>
                                    <span class:bad=bad>{line}</span>
                                </span>
                            </span>
                            <div class="pick">
                                <button class="ghost" title="More" class:on=move || row_menu.with(|open| open.as_deref() == Some(menu_name.as_str())) && app.menu.get() == "plugin-row"
                                    on:click=move |_| {
                                        let same = row_menu.with_untracked(|open| open.as_deref() == Some(open_name.as_str()));
                                        if same && app.menu.get_untracked() == "plugin-row" {
                                            app.menu.set("");
                                        } else {
                                            row_menu.set(Some(open_name.clone()));
                                            app.menu.set("plugin-row");
                                        }
                                    }>{icon("more")}</button>
                                <Appear when=Signal::derive({ let name = name.clone(); move || app.menu.get() == "plugin-row" && row_menu.with(|open| open.as_deref() == Some(name.as_str())) }) motion="pop">
                                    <div class="menu down right">
                                        {homepage.clone().map(|url| view! {
                                            <button class="item" on:click=move |_| { app.menu.set(""); open_page(url.clone()); }>
                                                {icon("globe")}<span class="item-text">"Open its page"</span>
                                            </button>
                                        })}
                                        <button class="item" on:click=move |_| { app.menu.set(""); use_native(app); }>
                                            {icon("settings")}<span class="item-text">"Manage in the native window"</span>
                                        </button>
                                    </div>
                                </Appear>
                            </div>
                        </div>
                    }
                }).collect_view()}
                {(!whole_list && !rest.is_empty()).then(|| {
                    let named = match rest.len() {
                        1..=3 => rest.join(", "),
                        _ => format!("{} and {} more", rest[..3].join(", "), rest.len() - 3),
                    };
                    view! { <p class="mine-rest">{named}</p> }
                })}
            </section>
        }
    };

    view! {
        <div class="page plugins-page">
            <div class="page-column">
                <header class="page-head">
                    <h1>"Plugins"</h1>
                    <div class="pick">
                        <button class="ghost" title="More" class:on=move || app.menu.get() == "plugins-more"
                            on:click=move |_| app.menu.update(|open| *open = if *open == "plugins-more" { "" } else { "plugins-more" })>{icon("more")}</button>
                        <Appear when=Signal::derive(move || app.menu.get() == "plugins-more") motion="pop">
                            <div class="menu down right">
                                <button class="item" on:click=move |_| { app.menu.set(""); listed.set(None); read(app, order.get_untracked(), listed); }>
                                    {icon("arrow")}<span class="item-text">"Read the Workshop again"</span>
                                </button>
                                <button class="item" on:click=move |_| { app.menu.set(""); open_page(WORKSHOP.to_owned()); }>
                                    {icon("globe")}<span class="item-text">"Open the Workshop's site"</span>
                                </button>
                            </div>
                        </Appear>
                    </div>
                </header>
                <div class="page-tools">
                    <label class="search-field">
                        {icon("search")}
                        <input placeholder="Search" prop:value=move || search.get()
                            on:input=move |event| { search.set(event_target_value(&event)); whole.set(None); }/>
                    </label>
                    <div class="segmented">
                        {TABS.iter().enumerate().map(|(at, (title, _))| view! {
                            <button class:on=move || tab.get() == at on:click=move |_| { tab.set(at); whole.set(None); }>{*title}</button>
                        }).collect_view()}
                    </div>
                    <div class="pick">
                        <button class="ghost" title="Order" class:on=move || app.menu.get() == "plugins-order"
                            on:click=move |_| app.menu.update(|open| *open = if *open == "plugins-order" { "" } else { "plugins-order" })>{icon("lines")}</button>
                        <Appear when=Signal::derive(move || app.menu.get() == "plugins-order") motion="pop">
                            <div class="menu down right">
                                <div class="menu-title">"Order"</div>
                                {ORDERS.iter().map(|(name, title)| view! {
                                    <button class="item" on:click=move |_| {
                                        app.menu.set("");
                                        order.set(name);
                                        listed.set(None);
                                        whole.set(Some("Everything".to_owned()));
                                        read(app, name, listed);
                                    }>
                                        <span class="item-text">{*title}</span>
                                        {move || (order.get() == *name).then(|| icon("check"))}
                                    </button>
                                }).collect_view()}
                            </div>
                        </Appear>
                    </div>
                    <div class="pick">
                        <button class="add-button" class:on=move || app.menu.get() == "plugins-add"
                            on:click=move |_| app.menu.update(|open| *open = if *open == "plugins-add" { "" } else { "plugins-add" })>
                            "Add"{icon("down")}
                        </button>
                        <Appear when=Signal::derive(move || app.menu.get() == "plugins-add") motion="pop">
                            <div class="menu down right wide">
                                <button class="item" on:click=move |_| { app.menu.set(""); use_native(app); }>
                                    {icon("plus")}
                                    <span class="item-text">"Install from the Workshop"<small>"Opens the native window, where plugins are installed and switched on"</small></span>
                                </button>
                                <button class="item" on:click=move |_| { app.menu.set(""); open_page(WORKSHOP.to_owned()); }>
                                    {icon("globe")}
                                    <span class="item-text">"Browse the Workshop's site"<small>"In your browser"</small></span>
                                </button>
                            </div>
                        </Appear>
                    </div>
                </div>
                {yours}
                {shelves}
            </div>
            <Appear when=Signal::derive(move || detail.with(Option::is_some)) motion="sheet">
                {move || detail.get().map(|listing| {
                    let homepage = listing.homepage.clone();
                    view! {
                        <div class="veil" on:click=move |_| detail.set(None)>
                            <div class="sheet" on:click=|event| event.stop_propagation()>
                                <header class="sheet-head">
                                    <div class="detail-title">
                                        {cover(&listing)}
                                        <div class="stack">
                                            <h2>{listing.name.clone()}</h2>
                                            <small>{format!("{} · {}{}", listing.kind_title(), listing.version, if listing.author.is_empty() { String::new() } else { format!(" · By {}", listing.author) })}</small>
                                        </div>
                                    </div>
                                    <button class="ghost" title="Close" on:click=move |_| detail.set(None)>{icon("close")}</button>
                                </header>
                                <p class="detail-about">{listing.description.clone()}</p>
                                {(!listing.permissions.is_empty()).then(|| view! {
                                    <h3>"It may"</h3>
                                    <ul class="detail-list">{listing.permissions.iter().map(|line| view! { <li>{line.clone()}</li> }).collect_view()}</ul>
                                })}
                                {listing.unfit.clone().map(|why| view! { <p class="hint bad">{why}</p> })}
                                <p class="hint">
                                    {match &listing.installed {
                                        Some(version) => format!("Installed here, version {version}. It is switched on, updated and removed in the native window."),
                                        None => "An interface reads the Workshop but cannot install from it: installing is done in the native window.".to_owned(),
                                    }}
                                </p>
                                <div class="card-actions">
                                    {homepage.map(|url| view! { <button class="plain" on:click=move |_| open_page(url.clone())>"Open its page"</button> })}
                                    <button class="primary" on:click=move |_| use_native(app)>
                                        {if listing.installed.is_some() { "Manage in the native window" } else { "Install in the native window" }}
                                    </button>
                                </div>
                            </div>
                        </div>
                    }
                })}
            </Appear>
        </div>
    }
}
