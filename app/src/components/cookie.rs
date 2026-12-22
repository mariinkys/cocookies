use leptos::prelude::*;

const TRAYS: [&str; 4] = ["#c9d6ff", "#ffe3a1", "#ffd0d6", "#d3ecdf"];
const DOUGHS: [(&str, &str, &str); 4] = [
    ("#f0b35c", "#cf8432", "#4a2115"),
    ("#f7d594", "#dba850", "#b52b4e"),
    ("#9c5c35", "#74401f", "#fff0d2"),
    ("#e5b877", "#bd8542", "#4a2115"),
];
const CHIPS: [(u32, u32); 9] = [
    (36, 34),
    (58, 28),
    (72, 44),
    (52, 48),
    (30, 54),
    (64, 64),
    (44, 68),
    (26, 42),
    (54, 78),
];

/// Every recipe without a photo gets its own cookie, always the same for the same title.
#[component]
pub fn Cookie(title: String) -> impl IntoView {
    let seed = title.bytes().fold(2_166_136_261u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    });
    let pick = |shift: u32, options: u32| ((seed >> shift) % options) as usize;

    let tray = TRAYS[pick(3, 4)];
    let (dough, edge, chip) = DOUGHS[pick(7, 4)];
    let angle = pick(11, 60);
    let shape = match pick(17, 5) {
        0 => scalloped(dough, edge).into_any(),
        1 => ring(dough, edge).into_any(),
        2 => square(dough, edge).into_any(),
        3 => cat(dough, edge, chip).into_any(),
        _ => round(dough, edge, chip, seed).into_any(),
    };
    let rotation = if pick(17, 5) == 3 { 0 } else { angle };

    view! {
        <svg viewBox="0 0 100 100" class="size-full" aria-hidden="true">
            <rect width="100" height="100" fill=tray />
            <g transform=format!("rotate({rotation} 50 50)")>{shape}</g>
        </svg>
    }
}

fn round(dough: &'static str, edge: &'static str, chip: &'static str, seed: u32) -> impl IntoView {
    let chips = CHIPS.into_iter().enumerate().map(move |(i, (x, y))| {
        let radius = 3 + (seed >> (i * 2)) % 3;
        view! { <circle cx=x cy=y r=radius fill=chip /> }
    });
    view! {
        <circle cx="50" cy="51.5" r="37" fill=edge />
        <circle cx="50" cy="50" r="36" fill=dough />
        {chips.collect_view()}
    }
}

fn around(count: usize, item: impl Fn(String) -> AnyView) -> Vec<AnyView> {
    (0..count)
        .map(|i| item(format!("rotate({} 50 50)", i * 360 / count)))
        .collect()
}

fn scalloped(dough: &'static str, edge: &'static str) -> impl IntoView {
    view! {
        {around(
            18,
            |turn| view! { <circle cx="50" cy="17" r="6.5" fill=edge transform=turn /> }.into_any(),
        )}
        <circle cx="50" cy="50" r="33" fill=dough />
        <circle cx="50" cy="50" r="26" fill="none" stroke=edge stroke-width="1.5" />
        {around(
            8,
            |turn| view! { <circle cx="50" cy="33" r="1.8" fill=edge transform=turn /> }.into_any(),
        )}
        <circle cx="50" cy="50" r="1.8" fill=edge />
    }
}

fn ring(dough: &'static str, edge: &'static str) -> impl IntoView {
    view! {
        <circle cx="50" cy="50" r="25" fill="none" stroke=edge stroke-width="25" />
        <circle cx="50" cy="50" r="25" fill="none" stroke=dough stroke-width="22" />
        {around(
            20,
            |turn| {
                view! {
                    <path
                        d="M47 14 Q54 25 48 36"
                        fill="none"
                        stroke=edge
                        stroke-width="1.6"
                        stroke-linecap="round"
                        transform=turn
                    />
                }
                    .into_any()
            },
        )}
    }
}

fn square(dough: &'static str, edge: &'static str) -> impl IntoView {
    let holes = (0..9).map(|i| {
        let (x, y) = (36 + i % 3 * 14, 36 + i / 3 * 14);
        view! { <circle cx=x cy=y r="1.8" fill=edge /> }
    });
    view! {
        <rect
            x="20"
            y="20"
            width="60"
            height="60"
            rx="3"
            fill=dough
            stroke=edge
            stroke-width="7"
            stroke-dasharray="0.1 8.3"
            stroke-linecap="round"
        />
        <rect x="19" y="19" width="62" height="62" rx="5" fill=dough />
        <rect x="26" y="26" width="48" height="48" rx="3" fill="none" stroke=edge stroke-width="1.5" />
        {holes.collect_view()}
    }
}

fn cat(dough: &'static str, edge: &'static str, chip: &'static str) -> impl IntoView {
    view! {
        <path
            d="M21 50 L22 20 Q23 15 28 18 L44 27 L56 27 L72 18 Q77 15 78 20 L79 50 Z"
            fill=dough
            stroke=edge
            stroke-width="2"
        />
        <circle cx="50" cy="55" r="32" fill=edge />
        <circle cx="50" cy="54" r="31" fill=dough />
        <circle cx="38" cy="51" r="4.5" fill=chip />
        <circle cx="62" cy="51" r="4.5" fill=chip />
        <path d="M46 59 H54 L50 63.5 Z" fill=chip stroke=chip stroke-width="1.5" stroke-linejoin="round" />
        <path
            d="M50 63 Q50 69 44 68 M50 63 Q50 69 56 68 M31 60 L22 58 M31 64 L23 66 M69 60 L78 58 M69 64 L77 66"
            fill="none"
            stroke=chip
            stroke-width="1.6"
            stroke-linecap="round"
        />
        <circle cx="42" cy="34" r="2.6" fill=chip />
        <circle cx="60" cy="38" r="2" fill=chip />
        <circle cx="38" cy="76" r="2.4" fill=chip />
        <circle cx="62" cy="77" r="2.8" fill=chip />
    }
}
