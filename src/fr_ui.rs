//! The French of what the SolidCraft window shows: field hints and errors, the progress bar,
//! the log line and refusals. The reply an agent reads, the CSV and the DXF keep the plugin's
//! own English; only the wasm guest calls this, at the four points where text leaves for the
//! window. Vocabulary: `fr/GLOSSAIRE.md`.

use serde_json::Value;

// ---------------------------------------------------------------------------
// Exact translations (no template)
// ---------------------------------------------------------------------------

const TRANSLATIONS: &[(&str, &str)] = &[
    (
        "Along a line: pick a line (a sketch line, a model edge or a wall face)",
        "Le long d'une ligne : choisir une ligne (une ligne de croquis, une arête ou une face de mur)",
    ),
    (
        "Edit changes one cabinet: pick a board of only one",
        "Modifier ne change qu'un seul caisson : choisir un panneau d'un seul caisson",
    ),
    (
        "width is too small for the panels and dividers",
        "la largeur est trop petite pour les panneaux et les séparations",
    ),
    (
        "From Woodwork settings",
        "Des réglages Woodwork",
    ),
    (
        "Kind must be box or sled",
        "Le type doit être box ou sled",
    ),
    (
        "Pick a part of each cabinet to apply the settings to, or send [] for every cabinet",
        "Choisir une partie de chaque caisson pour appliquer les réglages, ou envoyer [] pour tous les caissons",
    ),
    (
        "`_openings` must be none, front, back, sides, both, front_sides, back_sides or all",
        "`_openings` doit être none, front, back, sides, both, front_sides, back_sides ou all",
    ),
    (
        "`biscuit` must be 0, 10, 20 or domino",
        "`biscuit` doit être 0, 10, 20 ou domino",
    ),
    (
        "`pocket_face` must be outside or inside",
        "`pocket_face` doit être outside ou inside",
    ),
    (
        "`runner_pitch` must be 0 (off) or 32 mm or more",
        "`runner_pitch` doit être 0 (désactivé) ou 32 mm ou plus",
    ),
    (
        "a corner cabinet stays a corner cabinet",
        "un caisson d'angle reste un caisson d'angle",
    ),
    (
        "a grip edge goes on the top or the bottom edge (Handle position), not the middle",
        "une prise de main se place sur le bord supérieur ou inférieur (Position de poignée), pas au milieu",
    ),
    (
        "a grip edge or finger groove needs flat fronts, not shaker or glass",
        "une prise de main ou une gorge demande des façades plates, pas shaker ou verre",
    ),
    (
        "a hinge model's copy was not found",
        "la copie d'un modèle de charnière est introuvable",
    ),
    (
        "a shaker frame must be 55 to 150 mm wide",
        "un cadre shaker doit mesurer 55 à 150 mm de large",
    ),
    (
        "action must be change, above, below, remove or top",
        "L'action doit être change, above, below, remove ou top",
    ),
    (
        "banding must be none, 0.4, 1 or 2",
        "Le chant doit être none, 0.4, 1 ou 2",
    ),
    (
        "boards must be one piece or split",
        "Les panneaux doivent être one piece ou split",
    ),
    (
        "body without bbox",
        "corps sans boîte englobante",
    ),
    (
        "bottom must be full or rails",
        "Le dessous doit être full ou rails",
    ),
    (
        "broken tree",
        "arbre cassé",
    ),
    (
        "corner must be auto, left or right",
        "Le coin doit être auto, left ou right",
    ),
    (
        "diagrams must be yes or no",
        "Les plans de découpe doivent être yes ou no",
    ),
    (
        "door_handles must be none, knob, pull, grip or groove",
        "door_handles doit être none, knob, pull, grip ou groove",
    ),
    (
        "door_hinge must be left or right",
        "door_hinge doit être left ou right",
    ),
    (
        "doors must be none, hinged left or hinged right",
        "Les portes doivent être none, hinged left ou hinged right",
    ),
    (
        "drawer_front must be separate or integrated",
        "drawer_front doit être separate ou integrated",
    ),
    (
        "drawer_joints must be none or finger",
        "drawer_joints doit être none ou finger",
    ),
    (
        "drawer_stack must be a list",
        "drawer_stack doit être une liste",
    ),
    (
        "drawers_at must be top or bottom",
        "drawers_at doit être top ou bottom",
    ),
    (
        "file: a file name of letters, digits, spaces, - _ and . only, such as kitchen",
        "fichier : un nom de fichier de lettres, chiffres, espaces, - _ et . uniquement, par exemple kitchen",
    ),
    (
        "format must be pdf, csv, labels or dxf",
        "Le format doit être pdf, csv, labels ou dxf",
    ),
    (
        "front_style must be flat, vertical, horizontal, shaker or glass",
        "front_style doit être flat, vertical, horizontal, shaker ou glass",
    ),
    (
        "fronts must be overlay or inset",
        "Les façades doivent être overlay ou inset",
    ),
    (
        "groove_shape must be square, round or v",
        "groove_shape doit être square, round ou v",
    ),
    (
        "handle_position must be auto, top, middle or bottom",
        "handle_position doit être auto, top, middle ou bottom",
    ),
    (
        "hardware_models must be on, off or cut",
        "hardware_models doit être on, off ou cut",
    ),
    (
        "hinge_angle must be 95, 110 or 165",
        "hinge_angle doit être 95, 110 ou 165",
    ),
    (
        "inspect.measure returned no bodies",
        "inspect.measure n'a retourné aucun corps",
    ),
    (
        "it does not remember how it was made: only a cabinet made by Woodwork 0.1.7 or later can be edited",
        "il ne se souvient pas comment il a été fabriqué : seul un caisson créé par Woodwork 0.1.7 ou ultérieur peut être modifié",
    ),
    (
        "kind must be end or filler",
        "Le type doit être end ou filler",
    ),
    (
        "match must be no or selected",
        "La correspondance doit être no ou selected",
    ),
    (
        "no standard undermount slide is that long",
        "aucune coulisse sous tiroir standard n'est assez longue",
    ),
    (
        "pick a drawer, or a board of a cabinet to add a drawer on top",
        "choisir un tiroir, ou un panneau d'un caisson pour ajouter un tiroir dessus",
    ),
    (
        "pick a straight edge",
        "choisir une arête droite",
    ),
    (
        "pick the cabinet's Side L or Side R for the panel, or choose a side",
        "choisir le Côté G ou le Côté D du caisson pour la joue, ou choisir un côté",
    ),
    (
        "plinth_type must be board, notch, legs or casters",
        "plinth_type doit être board, notch, legs ou casters",
    ),
    (
        "reply must be full or short",
        "La réponse doit être full ou short",
    ),
    (
        "scope must be cabinet or parts",
        "La portée doit être cabinet ou parts",
    ),
    (
        "scope must be selected or all",
        "La portée doit être selected ou all",
    ),
    (
        "select a cabinet, worktop or base, or some of its parts, first",
        "d'abord sélectionner un caisson, un plan de travail ou une base, ou certaines de ses parties",
    ),
    (
        "select a part of a cabinet first",
        "d'abord sélectionner une partie d'un caisson",
    ),
    (
        "shape must be L-shaped or diagonal",
        "La forme doit être L-shaped ou diagonal",
    ),
    (
        "sheet must be 2440x1220, 2500x1250, 2800x2070 or 3050x1530",
        "Le format de panneau doit être 2440x1220, 2500x1250, 2800x2070 ou 3050x1530",
    ),
    (
        "shelf_support must be pins or strips",
        "Le support d'étagère doit être pins ou strips",
    ),
    (
        "side must be auto, left or right",
        "Le côté doit être auto, left ou right",
    ),
    (
        "size must be finished or cut",
        "La taille doit être finished ou cut",
    ),
    (
        "slide_length must be auto or a standard length such as 450 mm or 18 in",
        "slide_length doit être auto ou une longueur standard comme 450 mm ou 18 in",
    ),
    (
        "slide_position must be bottom, middle or top",
        "slide_position doit être bottom, middle ou top",
    ),
    (
        "slide_type must be partial, full, over, wood, strips, under_partial or under_full",
        "slide_type doit être partial, full, over, wood, strips, under_partial ou under_full",
    ),
    (
        "the cabinets' joints leave no room for the caster blocks under the frame:                         move the cabinets so their sides line up",
        "les assemblages des caissons ne laissent pas de place pour les cales de roulette sous le bâti : déplacer les caissons pour que leurs côtés s'alignent",
    ),
    (
        "the design has no boards to list",
        "la conception n'a aucun panneau à lister",
    ),
    (
        "the face has no edges",
        "la face n'a pas d'arêtes",
    ),
    (
        "the front grooves are too close for their depth",
        "les rainures de façade sont trop proches pour leur profondeur",
    ),
    (
        "the grip gap must be 5 to 50 mm",
        "le jeu de prise doit mesurer 5 à 50 mm",
    ),
    (
        "the line's ends are not in the sketch",
        "les extrémités de la ligne ne sont pas dans le croquis",
    ),
    (
        "the picked edge has no length",
        "l'arête choisie n'a pas de longueur",
    ),
    (
        "the picked edge is not on its body any more",
        "l'arête choisie n'est plus sur son corps",
    ),
    (
        "the picked face is not on its body any more",
        "la face choisie n'est plus sur son corps",
    ),
    (
        "the tool's opening must lie between the sides of one cabinet",
        "l'ouverture de l'outil doit se situer entre les côtés d'un seul caisson",
    ),
    (
        "the tool's opening must lie on a piece with a torsion box",
        "l'ouverture de l'outil doit se situer sur une pièce avec un caisson de torsion",
    ),
    (
        "the tool's opening must lie on one piece",
        "l'ouverture de l'outil doit se situer sur une seule pièce",
    ),
    (
        "top must be auto, full or rails",
        "Le dessus doit être auto, full ou rails",
    ),
    (
        "units must be mm or in",
        "Les unités doivent être mm ou in",
    ),
    (
        "wall_mount must be none, cleat, rail or steel",
        "wall_mount doit être none, cleat, rail ou steel",
    ),
];

// ---------------------------------------------------------------------------
// Template translations (named holes like {name})
// ---------------------------------------------------------------------------

const TEMPLATES: &[(&str, &str)] = &[
    (
        "Apply settings would lose what Woodwork did not make: {}. Tick Rebuild anyway to build them again without them, or move them out of the cabinets first.",
        "Appliquer les réglages ferait perdre ce que Woodwork n'a pas fabriqué : {}. Cocher Reconstruire quand même pour les reconstruire sans eux, ou les déplacer hors des caissons d'abord.",
    ),
    (
        "Editing {name}",
        "Modification de {name}",
    ),
    (
        "Editing {name}: cabinets picked beside its board are added to it",
        "Modification de {name} : les caissons choisis à côté de son panneau y sont ajoutés",
    ),
    (
        "Front height: {} doesn't fit; {} is left",
        "Hauteur de façade : {} ne convient pas ; il reste {}",
    ),
    (
        "In {name}, as set in General",
        "Dans {name}, comme réglé dans Général",
    ),
    (
        "`{body}` is not part of a cabinet",
        "`{body}` ne fait pas partie d'un caisson",
    ),
    (
        "`{body}` is not part of a cabinet, a worktop or a base",
        "`{body}` ne fait pas partie d'un caisson, d'un plan de travail ou d'une base",
    ),
    (
        "`{cabinet}` already has {called} on its {side}",
        "`{cabinet}` a déjà {called} sur son {side}",
    ),
    (
        "`{cabinet}` does not remember how it was made: panels need a cabinet made by Woodwork 0.1.7 or later",
        "`{cabinet}` ne se souvient pas comment il a été fabriqué : les panneaux nécessitent un caisson créé par Woodwork 0.1.7 ou ultérieur",
    ),
    (
        "`{cabinet}` has no parameters",
        "`{cabinet}` n'a pas de paramètres",
    ),
    (
        "`{key}` cannot be edited: what is not per cabinet is Woodwork settings', for new cabinets and Apply settings",
        "`{key}` ne peut pas être modifié : ce qui n'est pas par caisson relève des réglages Woodwork, pour les nouveaux caissons et Appliquer les réglages",
    ),
    (
        "`{key}` is only for a {kind}",
        "`{key}` est réservé à un {kind}",
    ),
    (
        "`{key}` must be a number",
        "`{key}` doit être un nombre",
    ),
    (
        "`{key}` must be {min} to {max} mm",
        "`{key}` doit mesurer {min} à {max} mm",
    ),
    (
        "`{k}` is a Woodwork setting, for the whole design: set it in Woodwork settings, then Apply settings to this cabinet",
        "`{k}` est un réglage Woodwork, pour toute la conception : le définir dans les réglages Woodwork, puis Appliquer les réglages à ce caisson",
    ),
    (
        "`{name} {s}` is missing",
        "`{name} {s}` est manquant",
    ),
    (
        "`{name}` has no component",
        "`{name}` n'a pas de composant",
    ),
    (
        "`{name}` would lose what Woodwork did not make: {}. Tick Rebuild anyway to build it again without them, or move them out of the cabinet first.",
        "`{name}` ferait perdre ce que Woodwork n'a pas fabriqué : {}. Cocher Reconstruire quand même pour le reconstruire sans eux, ou les déplacer hors du caisson d'abord.",
    ),
    (
        "`{picked}` is not part of a cabinet",
        "`{picked}` ne fait pas partie d'un caisson",
    ),
    (
        "`{side}` is too thin for a counterbored connector bolt: sides need {} mm or more",
        "`{side}` est trop mince pour un boulon d'assemblage à contrebore : les côtés doivent mesurer {} mm ou plus",
    ),
    (
        "`{wanted}` is missing",
        "`{wanted}` est manquant",
    ),
    (
        "a drawer at its least, {}, doesn't fit: make the cabinet taller",
        "un tiroir à son minimum, {}, ne convient pas : rendre le caisson plus haut",
    ),
    (
        "a finger groove needs fronts over {} mm",
        "une gorge demande des façades de plus de {} mm",
    ),
    (
        "a grip edge needs fronts over {GRIP_LAND} mm",
        "une prise de main demande des façades de plus de {GRIP_LAND} mm",
    ),
    (
        "a shaker panel must be 3 to {} mm thick",
        "un panneau shaker doit avoir 3 à {} mm d'épaisseur",
    ),
    (
        "doors are too small for a {fw} mm shaker frame: {} mm or more",
        "les portes sont trop petites pour un cadre shaker de {fw} mm : {} mm ou plus",
    ),
    (
        "drawer {k} is not one of the cabinet's {n} drawers",
        "le tiroir {k} ne fait pas partie des {n} tiroirs du caisson",
    ),
    (
        "name: `{name}` would read as a part of the cabinet `{cabinet}`; choose another",
        "nom : `{name}` serait lu comme une partie du caisson `{cabinet}` ; en choisir un autre",
    ),
    (
        "name: `{name}` would share its parameters with `{other}`; choose another",
        "nom : `{name}` partagerait ses paramètres avec `{other}` ; en choisir un autre",
    ),
    (
        "name: `{name}` would share its saved values with `{other}`; choose another",
        "nom : `{name}` partagerait ses valeurs sauvegardées avec `{other}` ; en choisir un autre",
    ),
    (
        "name: the torsion box `{made}` would share its sizes' parameters with the cabinet `{other}`; choose another name",
        "nom : le caisson de torsion `{made}` partagerait ses paramètres de dimensions avec le caisson `{other}` ; en choisir un autre",
    ),
    (
        "no component `{name}`",
        "aucun composant `{name}`",
    ),
    (
        "price `{entry}`: write it as name = price",
        "prix `{entry}` : écrire sous la forme nom = prix",
    ),
    (
        "price `{entry}`: {price} is not a price",
        "prix `{entry}` : {price} n'est pas un prix",
    ),
    (
        "sheet size `{entry}` (Sheet size by material, in the cut list or its settings): a material, and sides from 100 to 6000 mm",
        "format de panneau `{entry}` (Format de panneau par matériau, dans la liste de débit ou ses réglages) : un matériau, et des côtés de 100 à 6000 mm",
    ),
    (
        "sheet size: `{name}` is given twice (Sheet size by material, in the cut list or its settings)",
        "format de panneau : `{name}` est donné deux fois (Format de panneau par matériau, dans la liste de débit ou ses réglages)",
    ),
    (
        "the drawer boxes are {box_mm:.0} mm deep: no standard slide fits (the shortest is {shortest}, with {SLIDE_CLEAR} mm behind it)",
        "les caissons de tiroirs mesurent {box_mm:.0} mm de profondeur : aucune coulisse standard ne convient (la plus courte est {shortest}, avec {SLIDE_CLEAR} mm derrière)",
    ),
    (
        "the front grooves' depth must be 0.5 to {most} mm in a {t} mm front",
        "la profondeur des rainures de façade doit être de 0,5 à {most} mm dans une façade de {t} mm",
    ),
    (
        "the fronts are too low for a {gap} mm grip gap: {MIN_GRIPPED} mm must be left",
        "les façades sont trop basses pour un jeu de prise de {gap} mm : il doit rester {MIN_GRIPPED} mm",
    ),
    (
        "the line must run along X or Y (quarter turns only); this one is at {degrees:.1} degrees",
        "la ligne doit suivre X ou Y (quarts de tour uniquement) ; celle-ci est à {degrees:.1} degrés",
    ),
    (
        "the sketch has no curve `{curve}`",
        "le croquis n'a pas de courbe `{curve}`",
    ),
    (
        "unknown entry `{entry}`",
        "entrée inconnue `{entry}`",
    ),
    (
        "unknown material `{material}`",
        "matériau inconnu `{material}`",
    ),
    (
        "{key} must be a number of mm from 0 to {max}",
        "{key} doit être un nombre de mm de 0 à {max}",
    ),
    (
        "{key} must be a whole number, 1 or more",
        "{key} doit être un nombre entier, 1 ou plus",
    ),
    (
        "{turned} open doors and drawers need about {needed} commands, more than the 256 a run may use: close them, or draw with Selected cabinet",
        "{turned} portes et tiroirs ouverts nécessitent environ {needed} commandes, plus que les 256 qu'une exécution peut utiliser : les fermer, ou dessiner avec Caisson sélectionné",
    ),
    (
        "{what} from line: pick a sketch line or an edge",
        "{what} depuis la ligne : choisir une ligne de croquis ou une arête",
    ),
    (
        "{who} was made by a newer Woodwork (spec {spec}): update Woodwork to edit it",
        "{who} a été créé par une version plus récente de Woodwork (spec {spec}) : mettre à jour Woodwork pour le modifier",
    ),
    (
        "{why}: new cabinets would be refused",
        "{why} : les nouveaux caissons seraient refusés",
    ),
    (
        "{why}: nothing is made or previewed until this is changed",
        "{why} : rien n'est fabriqué ni prévisualisé tant que ceci n'est pas modifié",
    ),
    (
        "{}: pick a board of a drawer (its front, a side or the bottom); with the cabinet picked, Add on top",
        "{} : choisir un panneau d'un tiroir (sa façade, un côté ou le fond) ; avec le caisson sélectionné, Ajouter dessus",
    ),
];

// ---------------------------------------------------------------------------
// Template matching
// ---------------------------------------------------------------------------

/// A template cut at its holes: the fixed pieces (one more than the holes) and each hole's
/// name, empty for `{}`. A `{` with no `}` is kept as text.
fn pieces(template: &str) -> (Vec<&str>, Vec<&str>) {
    let (mut fixed, mut names) = (Vec::new(), Vec::new());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        fixed.push(&rest[..open]);
        names.push(&rest[open + 1..open + close]);
        rest = &rest[open + close + 1..];
    }
    fixed.push(rest);
    (fixed, names)
}

/// The values of the template's holes in `message`, in order, or `None` when the fixed
/// pieces are not all there. A hole takes the shortest text up to the next fixed piece.
fn holes(fixed: &[&str], message: &str) -> Option<Vec<String>> {
    let (first, last) = (fixed.first()?, fixed.last()?);
    if fixed.len() == 1 {
        return (message == *first).then(Vec::new);
    }
    let mut rest = message.strip_prefix(first)?;
    rest = rest.strip_suffix(last)?;
    let mut values = Vec::new();
    for piece in &fixed[1..fixed.len() - 1] {
        let at = rest.find(piece)?;
        values.push(rest[..at].to_string());
        rest = &rest[at + piece.len()..];
    }
    values.push(rest.to_string());
    Some(values)
}

/// The French template with the English holes' values: a named hole by its name, the
/// `{}` holes in the order they come in English.
fn fill(french: &str, names: &[&str], values: &[String]) -> String {
    let (fixed, holes) = pieces(french);
    let mut unnamed = names
        .iter()
        .zip(values)
        .filter(|(name, _)| name.is_empty())
        .map(|(_, value)| value.as_str());
    let mut out = String::new();
    for (i, piece) in fixed.iter().enumerate() {
        out.push_str(piece);
        let Some(hole) = holes.get(i) else { continue };
        let value = match hole.is_empty() {
            true => unnamed.next(),
            false => names
                .iter()
                .position(|name| name == hole)
                .and_then(|at| values.get(at))
                .map(String::as_str),
        };
        out.push_str(value.unwrap_or_default());
    }
    out
}

/// Try to match a message against the template table. Returns `Some(french)`
/// if the message matches a template, `None` otherwise.
fn match_template(message: &str) -> Option<String> {
    // The template with the most fixed text wins: `Editing {name}` would take any longer
    // message that starts with `Editing `.
    TEMPLATES
        .iter()
        .filter_map(|(english, french)| {
            let (fixed, names) = pieces(english);
            let values = holes(&fixed, message)?;
            let weight: usize = fixed.iter().map(|piece| piece.len()).sum();
            Some((weight, fill(french, &names, &values)))
        })
        .max_by_key(|(weight, _)| *weight)
        .map(|(_, french)| french)
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// One message in French; a message with no French is shown as it is.
pub fn text(message: &str) -> String {
    // 1. Exact match.
    for (en, fr) in TRANSLATIONS {
        if *en == message {
            return (*fr).to_string();
        }
    }
    // 2. Template match.
    if let Some(result) = match_template(message) {
        return result;
    }
    // 3. Unknown: return as-is.
    message.to_string()
}

/// Keys whose string values are translated.
const TRANSLATED_KEYS: &[&str] = &["hint", "error", "message"];

/// A dialog reply in French: every string under a `hint`, `error` or `message` key, at any
/// depth. Values, options and keys stay as they are.
pub fn reply(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, val) in map.iter_mut() {
                if TRANSLATED_KEYS.contains(&key.as_str()) {
                    match val.as_str() {
                        Some(s) => *val = Value::String(text(s)),
                        None => reply(val),
                    }
                } else {
                    reply(val);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr.iter_mut() {
                reply(item);
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The example required by the brief: template match.
    #[test]
    fn exemple_exige_gabarit() {
        assert_eq!(
            text("In Buanderie, as set in General"),
            "Dans Buanderie, comme réglé dans Général"
        );
    }

    /// A string with no translation is returned as-is.
    #[test]
    fn chaine_inconnue_rendue_telle_quelle() {
        let inconnu = "This string has no French translation at all";
        assert_eq!(text(inconnu), inconnu);
    }

    /// Holes at the ends, several `{}`, and the longer template first.
    #[test]
    fn gabarits_trous() {
        assert_eq!(text("Editing Buanderie"), "Modification de Buanderie");
        assert_eq!(
            text("Front height: 40 doesn't fit; 12 is left"),
            "Hauteur de façade : 40 ne convient pas ; il reste 12"
        );
        assert_eq!(
            text("`depth` must be a number"),
            "`depth` doit être un nombre"
        );
        assert!(
            text("Editing B: cabinets picked beside its board are added to it")
                .ends_with("y sont ajoutés")
        );
    }

    /// Every named hole of a French template is one of its English template's.
    #[test]
    fn trous_nommes_coherents() {
        for (english, french) in TEMPLATES {
            let (_, names) = pieces(english);
            let (_, holes) = pieces(french);
            for hole in holes.iter().filter(|hole| !hole.is_empty()) {
                assert!(names.contains(hole), "`{{{hole}}}` absent de {english}");
            }
        }
    }

    /// An exact translation is returned correctly.
    #[test]
    fn traduction_exacte() {
        assert_eq!(text("broken tree"), "arbre cassé");
    }

    /// `reply` translates strings under `hint`, `error`, `message` at depth,
    /// and leaves other keys untouched.
    #[test]
    fn reply_sur_objet_imbrique() {
        let mut v = json!({
            "hint": "broken tree",
            "data": {
                "error": "pick a straight edge",
                "value": "broken tree",
                "nested": {
                    "message": "pick a straight edge",
                    "options": ["broken tree"]
                }
            },
            "items": [
                {"hint": "pick a straight edge"},
                {"value": "pick a straight edge"}
            ]
        });

        reply(&mut v);

        // Translated keys.
        assert_eq!(v["hint"].as_str().unwrap(), "arbre cassé");
        assert_eq!(
            v["data"]["error"].as_str().unwrap(),
            "choisir une arête droite"
        );
        assert_eq!(
            v["data"]["nested"]["message"].as_str().unwrap(),
            "choisir une arête droite"
        );
        assert_eq!(
            v["items"][0]["hint"].as_str().unwrap(),
            "choisir une arête droite"
        );

        // Untouched keys.
        assert_eq!(v["data"]["value"].as_str().unwrap(), "broken tree");
        assert_eq!(
            v["items"][1]["value"].as_str().unwrap(),
            "pick a straight edge"
        );
        // The array under "options" is not under a translated key, so its strings stay.
        assert_eq!(
            v["data"]["nested"]["options"][0].as_str().unwrap(),
            "broken tree"
        );
    }

    /// A template with named holes: verify the extraction and fill.
    #[test]
    fn gabarit_trou_nomme() {
        let msg = "a grip edge needs fronts over 80 mm";
        let result = text(msg);
        assert_eq!(
            result,
            "une prise de main demande des façades de plus de 80 mm"
        );
    }

    /// Verify that `reply` on a non-object/non-array value does nothing.
    #[test]
    fn reply_sur_valeur_simple() {
        let mut v = json!("broken tree");
        reply(&mut v);
        // reply only translates under hint/error/message keys, not bare values.
        assert_eq!(v.as_str().unwrap(), "broken tree");
    }
}
