//! The French of the printed sheets. The reply, the CSV and the DXF keep the cut list's own
//! English (scripts, prices in Woodwork settings and tests match on it): only what a PDF prints
//! is turned into French here, with the vocabulary of `fr/GLOSSAIRE.md`.

use serde_json::Value;

/// A number as the cut list shows it, with a decimal comma: `18,5`, or inches as `23 1/4`.
pub(crate) fn num(v: &Value) -> String {
    super::shown(v).replace('.', ",")
}

/// The plural of a word that takes an `s` (pièce, panneau takes `x`).
pub(crate) fn plural(n: f64, one: &str, many: &str) -> String {
    match n == 1.0 {
        true => one.into(),
        false => many.into(),
    }
}

/// Woodwork's own materials, by their internal name.
const MATERIALS: [(&str, &str); 6] = [
    ("Birch plywood", "Contreplaqué bouleau"),
    ("White melamine", "Mélaminé blanc"),
    ("Softwood timber", "Résineux"),
    ("Oak", "Chêne"),
    ("Glass", "Verre"),
    ("Banding", "Chant"),
];

/// One of Woodwork's own materials in French; the user's own names stay, `Oak veneer` too.
pub(crate) fn material(name: &str) -> String {
    match MATERIALS.iter().find(|(en, _)| *en == name) {
        Some((_, fr)) => fr.to_string(),
        None => name.into(),
    }
}

/// A cost line that names one of Woodwork's materials, alone (`Banding`) or with its size
/// (`Birch plywood 18`, `Timber 48x98`, Woodwork's own timber): the material in French, the
/// size as it is.
pub(crate) fn sized(line: &str) -> String {
    let timber = [("Timber", "Résineux")];
    for (en, fr) in MATERIALS.iter().chain(timber.iter()) {
        let Some(rest) = line.strip_prefix(en) else {
            continue;
        };
        let digit = |r: &str| r.starts_with(|c: char| c.is_ascii_digit());
        if rest.is_empty() || rest.strip_prefix(' ').is_some_and(digit) {
            return format!("{fr}{rest}");
        }
    }
    line.into()
}

/// A hardware line's first words, longest first so that `Hinge, cup, half overlay` is not
/// read as `Hinge, cup`.
const ITEMS: [(&str, &str); 25] = [
    (
        "Hinge, cup, half overlay",
        "Charnière à boîtier, semi-applique",
    ),
    ("Hinge, cup", "Charnière à boîtier"),
    ("Drawer slide", "Coulisse de tiroir"),
    ("Shelf pilaster strip", "Crémaillère"),
    ("Shelf pin", "Taquet"),
    ("Shelf clip", "Taquet à clip"),
    ("Confirmat screw", "Vis Confirmat"),
    ("Pocket screw", "Vis en biais (pocket)"),
    ("Frame screw", "Vis de bâti"),
    ("Cam lock and bolt", "Excentrique et tige"),
    ("Connector bolt", "Boulon d'assemblage"),
    ("Washer", "Rondelle"),
    ("Dowel", "Tourillon"),
    ("Screw", "Vis"),
    ("Biscuit", "Lamelle"),
    ("Domino", "Domino"),
    ("Adjustable leg", "Pied réglable"),
    ("Caster, locking", "Roulette à frein"),
    ("Knob", "Bouton"),
    ("Pull", "Poignée barre"),
    ("Round part", "Pièce ronde"),
    ("Steel wall rail", "Rail mural en acier"),
    ("Cabinet hanger", "Ferrure de suspension"),
    ("Hardware", "Quincaillerie"),
    ("Glass", "Verre"),
];

/// Words inside a hardware line, after its first ones.
const WORDS: [(&str, &str); 5] = [
    ("full extension", "sortie totale"),
    ("partial extension", "sortie partielle"),
    ("undermount", "sous tiroir"),
    (", pair", ", la paire"),
    (" x ", " × "),
];

/// A hardware or cost line in French: its known first words, then the material it names.
pub(crate) fn item(line: &str) -> String {
    let mut out = sized(line);
    for (en, fr) in ITEMS {
        // whole words only: `Screw` is not the start of `Screwdriver`
        let Some(rest) = out.strip_prefix(en) else {
            continue;
        };
        if matches!(rest.chars().next(), None | Some(',' | ' ' | ':')) {
            out = format!("{fr}{rest}");
            break;
        }
    }
    for (en, fr) in WORDS {
        out = out.replace(en, fr);
    }
    // a round part names its material last: `Pièce ronde, Ø40 × 100 mm, Oak`
    match out.rsplit_once(", ") {
        Some((head, last)) if out.starts_with("Pièce ronde") => {
            format!("{head}, {}", material(last))
        }
        _ => out,
    }
}

/// A board's notes (`cutlist::NOTCHED`, `GROOVED`, `FINGERED`, a caster block), `; ` between.
/// The known notes hold a `; ` of their own, so they are replaced whole, before the
/// separators.
pub(crate) fn note(text: &str) -> String {
    let notes = [
        (
            crate::cutlist::NOTCHED,
            "entaillé pour la plinthe, cote prise au-dessus de l'entaille",
        ),
        (
            crate::cutlist::FINGERED,
            "assemblé à entures, cote prise sur les entures",
        ),
        (
            crate::cutlist::GROOVED,
            "rainuré pour les coulisses du tiroir",
        ),
        ("caster block", "cale de roulette"),
        (crate::cutlist::SUPPLIED, "fourni par vous, hors achat"),
        (crate::cutlist::MANUAL, "débit manuel en bois massif"),
    ];
    let mut out = text.to_string();
    for (en, fr) in notes {
        out = out.replace(en, fr);
    }
    out.replace("; ", " ; ")
}

/// A board's notes in a word each, for its label: `entaillé`, `entaillé, rainuré`.
pub(crate) fn mark(text: &str) -> String {
    let words = [
        (crate::cutlist::NOTCHED, "entaillé"),
        (crate::cutlist::GROOVED, "rainuré"),
        (crate::cutlist::FINGERED, "à entures"),
        ("caster block", "cale de roulette"),
        (crate::cutlist::SUPPLIED, "hors achat"),
        (crate::cutlist::MANUAL, "débit manuel"),
    ];
    let found: Vec<&str> = (words.iter())
        .filter(|(en, _)| text.contains(en))
        .map(|(_, fr)| *fr)
        .collect();
    match found.is_empty() {
        true => "voir la fiche".into(),
        false => found.join(", "),
    }
}

/// Why a part is not laid out (`oversize[].reason`).
pub(crate) fn reason(text: &str) -> &str {
    match text {
        "does not fit with its grain along the sheet" => {
            "ne tient pas avec son fil dans le sens du panneau"
        }
        "bigger than the sheet less its trim" => "plus grande que le panneau moins son délignage",
        other => other,
    }
}

/// A cost line's unit.
pub(crate) fn unit(text: &str) -> &str {
    match text {
        "sheet" => "panneau",
        "sheets" => "panneaux",
        "pcs" => "pièces",
        other => other,
    }
}

/// The banded edges of a board: `Lo2 La1`, two along its length and one along its width.
pub(crate) fn edges(length: u64, width: u64) -> String {
    let marks = [("Lo", length), ("La", width)];
    let banded = marks.iter().filter(|(_, n)| *n > 0);
    let marks: Vec<String> = banded.map(|(edge, n)| format!("{edge}{n}")).collect();
    marks.join(" ")
}
