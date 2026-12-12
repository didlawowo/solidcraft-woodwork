# Traduction française de l'interface — contrat commun à tous les lots

Ce fichier fige les règles et le vocabulaire. Chaque lot de traduction s'y tient, pour que
toute l'interface parle la même langue.

## Ce qui se traduit

Dans `plugin.json`, seulement les textes que l'utilisateur lit :

- `title` (titre d'un champ, d'un choix `oneOf`, d'une entrée) ;
- `description` (aide sous un champ ou un choix) ;
- `name` d'un **slot** (`"slots": [{"kind": "menu", "name": "Cabinet"}]`), c'est-à-dire le libellé
  du menu ou du ruban ;
- `x-solidcraft-section` et le `label` du groupe de ruban.

## Ce qui ne se traduit jamais

Tout le reste reste identique, octet pour octet : clés des champs (`"mode"`, `"width"`…),
`const`, `default`, `required`, `x-solidcraft-visible-when` (et ses `field`, `eq`, `in`),
`x-solidcraft-help` (liens vers la documentation anglaise), icônes, `name` d'une entrée,
`commands`, `version`, `id`, unités dans les valeurs. L'ordre des clés et la mise en forme
(une ligne par champ) ne changent pas non plus.

Les noms de matériaux internes (`Birch plywood`, `MDF`, `White melamine`, `Oak`) sont des
identifiants : leur `const` reste en anglais, seul leur `title` se traduit.

## Contrôle

`python scripts/check_translation.py --entries <entrées du lot>` doit afficher `OK`. Il refuse
toute différence hors des textes, et toute modification hors du lot par rapport à la branche de
base (`--base`, par défaut `origin/develop`, qui contient déjà les lots fusionnés). Il liste aussi les textes
encore identiques à l'anglais : seuls doivent rester ceux qui se disent pareil en français
(`PDF`, `CSV`, `DXF`, `Auto`, `Woodwork`, tailles chiffrées…).

## Style

- Français courant d'atelier, vouvoiement évité : phrases impersonnelles ou infinitif
  (« Choisir le matériau »), comme une interface d'application.
- Titres courts, majuscule au premier mot seulement. Unités : `mm`, `degrés`, espace insécable
  avant `:` inutile (pas d'espace spéciale dans le JSON).
- Une aide qui cite un autre champ le cite par son titre **français**, entre guillemets
  français : « Profondeur ».
- Accents complets, apostrophe droite `'`.

## Glossaire

| Anglais | Français |
|---|---|
| Cabinet | Caisson |
| Carcass | Caisson (corps du caisson) |
| Cabinets / Kitchen runs | Caissons / Linéaires de cuisine |
| Board / Boards | Panneau / Panneaux |
| Sheet / Sheet goods / Sheet size | Panneau / Panneaux en plaques / Format de panneau |
| Panel | Panneau (entrée « Panel » : Panneau) |
| End panel | Joue de finition |
| Side / Sides | Côté / Côtés |
| Top / Bottom | Dessus / Dessous |
| Back | Fond (panneau arrière) ; Arrière (position) |
| Shelf / Shelves | Étagère / Étagères |
| Shelf pin holes / Shelf support | Trous de taquets / Support d'étagère |
| Divider / Dividers | Séparation / Séparations |
| Door / Doors | Porte / Portes |
| Front / Fronts | Façade / Façades |
| Front style | Style de façade |
| Overlay / Overlaid / Inset | En applique / En applique / Encastrée |
| Reveal | Jeu |
| Drawer / Drawers | Tiroir / Tiroirs |
| Drawer box | Caisson de tiroir |
| Drawer front | Façade de tiroir |
| False back | Faux fond |
| Slide / Runner | Coulisse |
| Full extension / Partial extension | Sortie totale / Sortie partielle |
| Undermount | Coulisse sous tiroir |
| Hinge / Hinged left / Hinged right | Charnière / Charnières à gauche / Charnières à droite |
| Handle / Knob / Pull | Poignée / Bouton / Poignée barre |
| Finger groove / Grip edge / Grip gap | Gorge / Prise de main / Jeu de prise |
| Plinth / toe kick | Socle / plinthe |
| Kick board | Plinthe |
| Set-back | Retrait |
| Overhang | Débord |
| Wall mount / French cleat / Hanging rail | Fixation murale / Tasseau biseauté / Rail de suspension |
| Cleat | Tasseau |
| Rail / Rails | Traverse / Traverses |
| Stiffener | Raidisseur |
| Filler | Fileur |
| Pilaster strips | Crémaillères |
| Legs / Feet / Casters | Pieds / Patins / Roulettes |
| Worktop | Plan de travail |
| Torsion box | Caisson de torsion |
| Dog holes | Trous de valet |
| Joinery / Joint | Assemblage |
| Dowel / Dowels | Tourillon / Tourillons |
| Biscuit / Biscuits | Lamelle / Lamelles |
| Domino | Domino |
| Pocket screws | Vis en biais (pocket) |
| Confirmat screws | Vis Confirmat |
| Cam locks / Cam bolt | Excentriques / Tige d'excentrique |
| Connector bolts | Boulons d'assemblage |
| Dado / Groove / Rabbet (Rebated) | Rainure / Rainure / Feuillure (à feuillure) |
| Butt / Mitre / Finger joints | Bout à bout / Onglet / Entures (queues droites) |
| Edge banding | Chant / Placage de chant |
| Cut list | Liste de débit |
| Cutting diagrams / cutting layouts | Plans de découpe |
| Layout (worktop: runs or island) | Disposition |
| Saw kerf | Trait de scie |
| Edge trim | Délignage |
| Cut / Finished (sizes) | Cotes de coupe / Cotes finies |
| Labels | Étiquettes |
| Timber / Stock length / Stock depth | Bois massif / Longueur du brut / Profondeur du brut |
| Material | Matériau |
| Birch plywood / MDF / White melamine / Oak | Contreplaqué bouleau / MDF / Mélaminé blanc / Chêne |
| Thickness / Width / Height / Depth | Épaisseur / Largeur / Hauteur / Profondeur |
| Place / Along a line / At the origin | Placement / Le long d'une ligne / À l'origine |
| Selected / Edit picked / Match selected | Sélection / Modifier la sélection / Comme la sélection |
| Settings / Apply settings / Rebuild | Réglages / Appliquer les réglages / Reconstruire |
| Drawing | Plan |
| Hardware models / Fastener models | Modèles de quincaillerie / Modèles de fixations |
| See-through boards | Panneaux transparents |
| Keep / Leave as it is | Conserver / Laisser tel quel |
| Yes / No / None / Auto / On / Off | Oui / Non / Aucun / Auto / Activé / Désactivé |
