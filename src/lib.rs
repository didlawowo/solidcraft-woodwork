//! Woodworking plugin for SolidCraft. The modules are plain Rust that turn parameters into
//! app commands, so `cargo test` covers them; only `guest` touches the wasm bindings.

mod base;
mod blum;
mod cabinet;
mod corner;
mod cost;
mod cutlist;
mod drawing;
mod dxf;
mod edit;
mod fittings;
pub mod fr_ui;
mod hardware;
mod joint;
mod kit;
mod line;
mod material;
mod nesting;
mod panel;
mod pdf;
mod select;
mod settings;
mod worktop;

use kit::{check, num};
use serde_json::{json, Map, Value};

/// App commands with their arguments, in the order they run.
pub type Commands = Vec<(&'static str, Value)>;

/// Material's All of it (#397) for the part `body` belongs to: a worktop's pieces (its torsion
/// box's boards too, in a sheet material only; not its tool's shelf and battens or a wing's
/// legs), a base's boards (not its feet; a timber frame refused), or a cabinet's parts. A worktop or base remembers
/// `board` as its material (its metadata and saved dialog values), so Base, Apply settings and
/// Worktop run again keep it. The bodies to give it.
fn whole(body: &str, board: &str, run: Run) -> Result<Vec<String>, String> {
    let names = body_names(run)?;
    let all: Vec<String> = (names["bodies"].as_array().into_iter().flatten())
        .filter_map(|b| b["name"].as_str().map(String::from))
        .collect();
    let tree = run("component.list", json!({}))?;
    let components: Vec<&str> = (tree["components"].as_array().into_iter().flatten())
        .filter_map(|c| c["name"].as_str())
        .collect();
    let stored = run("storage.get", json!({}))?;
    let bases: Vec<String> = (stored["blobs"].as_array().into_iter().flatten())
        .filter_map(|b| b["name"].as_str())
        .filter(|n| n.starts_with("base/"))
        .map(String::from)
        .collect();
    // a cabinet of its own (`Bench box`, beside a worktop `Bench`) is no worktop's board
    let tops = worktop::owners(body, &components);
    let own = match (tops.is_empty(), select::owner(&names, body)) {
        (false, Some(c)) => {
            let about = run("component.metadata", json!({"component": c}))?;
            matches!(
                about["metadata"][edit::KEY]["entry"].as_str(),
                Some("cabinet" | "corner")
            )
        }
        _ => false,
    };
    let mut remembers = |component: &str, file: String, kind: &str| -> Result<bool, String> {
        let about = run("component.metadata", json!({"component": component}))?;
        let mut ours = about["metadata"][edit::KEY].clone();
        if ours["entry"] != kind {
            return Ok(false);
        }
        // refused before anything is written: what it remembers must build again
        check(
            ours["params"]["construction"] != "torsion" || material::SHEETS.contains(&board),
            "a torsion box is made of sheet: choose Birch plywood, MDF or White melamine as Material",
        )?;
        // a timber frame stays timber, and its kick boards take the cabinets' look when it is
        // made again
        check(
            !(kind == "base" && ours["params"]["frame_material"] == "timber"),
            &format!("`{component}` has a timber frame, which stays timber: change single boards with Selected parts"),
        )?;
        {
            ours["params"]["material"] = json!(board);
            let values = json!({ edit::KEY: ours });
            run(
                "component.metadata.set",
                json!({"component": component, "values": values}),
            )?;
            if let Ok(mut kept) = run("_get_blob", json!({"name": file})) {
                if kept.is_object() {
                    kept["material"] = json!(board);
                    run("_put_blob", json!({"name": file, "data": kept}))?;
                }
            }
        }
        Ok(true)
    };
    for top in tops.into_iter().filter(|_| !own) {
        if remembers(top, worktop::file(top), "worktop")? {
            let tool = [" Tool shelf", " Tool batten L", " Tool batten R"];
            return Ok((all.iter())
                .filter(|b| worktop::piece_of(b, top) && !fittings::is_leg(b))
                .filter(|b| !tool.iter().any(|t| b.ends_with(t)))
                .cloned()
                .collect());
        }
    }
    let files: Vec<&str> = bases.iter().map(String::as_str).collect();
    // `base::owner` gives the base's prefix, its file `base/<prefix>.json`
    if let Some(prefix) = base::owner(body, &files) {
        let file = format!("base/{prefix}.json");
        let name = (components.iter())
            .find(|c| base::file(c) == file)
            .map(|c| c.to_string());
        let is_base = match &name {
            Some(n) => remembers(n, file.clone(), "base")?,
            None => false,
        };
        if is_base {
            return Ok((all.iter())
                .filter(|b| base::owner(b, &[file.as_str()]).is_some() && !fittings::is_foot(b))
                .cloned()
                .collect());
        }
    }
    Ok(select::parts(
        &names,
        &select::piece(&[body.to_string()], &names)?,
    ))
}

/// Runs one app command and returns its result.
pub type Run<'a> = &'a mut dyn FnMut(&str, Value) -> Result<Value, String>;

/// Builds a cabinet as a component of its own inside whichever component is active, so that it
/// moves as one piece and a room can hold its cabinets. Gives its boards their material, and
/// leaves on the component how it was made, for Edit. Returns the summary and
/// `component.create`'s reply.
/// `design` is `document.inspect`'s reply.
fn make(entry: &str, params: &Value, design: &Value, run: Run) -> Result<(Value, Value), String> {
    let built = build(entry, params)?;
    // A drawer stack fitted to the room (#393): remembered as built.
    let mut params = params.clone();
    if let Some(stack) = built.1.get("drawer_stack") {
        params["drawers"] = json!(stack.as_array().map_or(0, Vec::len));
        params["drawer_stack"] = stack.clone();
        params["drawer_full"] = built.1["drawer_full"].clone();
    }
    let params = &params;
    // The hinges' and slides' shared sizes, the first time a cabinet needs them.
    if hardware::used(&built.0) {
        for (command, args) in hardware::parameters(design) {
            run(command, args)?;
        }
    }
    let (summary, made) = component(built, params, "Birch plywood", run)?;
    let name = summary["name"].as_str().unwrap_or_default();
    let remembered = edit::remember(entry, params, name);
    // What Edit's dialog shows for it, in a file of ours in the design (`edit::blob`), which its
    // hook can read (a read entry may not read component metadata: it counts as an edit
    // command). A file, not our main document: every hook parses that, with 10M fuel.
    let parts = summary["bodies"].as_array().into_iter().flatten();
    let copy = edit::copy(entry, params, name, parts.filter_map(Value::as_str));
    run(
        "component.metadata.set",
        json!({"component": name, "values": remembered}),
    )?;
    run("_put_blob", json!({"name": edit::blob(name), "data": copy}))?;
    Ok((summary, made))
}

/// The commands and summary of the builder of a box (`cabinet`) or corner cabinet.
fn build(entry: &str, params: &Value) -> Result<(Commands, Value), String> {
    match entry {
        "cabinet" => cabinet::build(params),
        _ => corner::build(params),
    }
}

/// Runs a builder's commands in a new component named after it, inside whichever component
/// is active, gives its bodies the `material` field's board (`default` without one), and goes
/// back to the component the user was working in. Returns the summary and
/// `component.create`'s reply.
fn component(
    (commands, mut summary): (Commands, Value),
    params: &Value,
    default: &str,
    run: Run,
) -> Result<(Value, Value), String> {
    // Which copy of the active component the user is working in: a component can stand in
    // the design several times, and its id alone would bring back the first copy.
    let tree = run("component.list", json!({"compact": true}))?;
    let path = tree["active_path"].clone();
    // The hardware models' definitions, at the root, the first time a cabinet copies them.
    if commands.iter().any(|c| c.0 == "occurrence.copy") {
        let definitions = hardware::definitions(&tree, &hardware::wanted(&commands));
        if !definitions.is_empty() {
            // Hidden each time: a `browser.visibility` in a plugin run is kept since 0.51.2
            // (tangency-labs/solidcraft#22153), and so `HOME` can stand on the origin.
            let mut home = hardware::home(&tree);
            for (command, args) in definitions {
                let new = command == "component.create" && args["name"] == hardware::HOME;
                let reply = run(command, args)?;
                if new {
                    home = reply["occurrence"].clone();
                }
            }
            run(
                "browser.visibility",
                json!({"visible": false, "paths": [[home]]}),
            )?;
            let mut back = json!({"component": tree["active"]});
            if let Some(copy) = path.as_array().and_then(|path| path.last()) {
                back["occurrence"] = copy.clone();
                back["path"] = path.clone();
            }
            run("component.activate", back)?;
        }
    }
    let made = run(
        "component.create",
        json!({"name": summary["name"], "grounded": false}),
    )?;
    summary["occurrence"] = made["occurrence"].clone();
    // A model's copy is moved into place (`hardware::copy`); one that cuts does so at the end.
    let mut cuts = Vec::new();
    // the components made inside it, by name: a move names one by `_component` (a worktop's
    // torsion box, #380), as its occurrence is known only once it is made
    let mut inner = serde_json::Map::new();
    for (command, mut args) in commands {
        if command == "component.create" {
            let name = args["name"].clone();
            let reply = run(command, args)?;
            if let Some(name) = name.as_str() {
                inner.insert(name.to_string(), reply["occurrence"].clone());
            }
            continue;
        }
        if let Some(name) = args.get("_component").and_then(Value::as_str) {
            args["occurrence"] = inner.get(name).cloned().unwrap_or_default();
            args.as_object_mut().map(|all| all.remove("_component"));
        }
        if command != "occurrence.copy" {
            run(command, args)?;
            continue;
        }
        let matrix = args["_matrix"].take();
        let cut = args["_cut"].take();
        if let Some(args) = args.as_object_mut() {
            args.retain(|key, _| !key.starts_with('_'));
        }
        let (parent, model) = (args["parent"].clone(), args["component"].clone());
        let copy = run(command, args)?;
        run(
            "occurrence.move",
            json!({"occurrence": copy["occurrence"], "matrix": matrix}),
        )?;
        if !cut.is_null() {
            cuts.push((copy["occurrence"].clone(), parent, cut, model));
        }
    }
    if !cuts.is_empty() {
        let tree = run("component.list", json!({"compact": true}))?;
        let mut active = Value::Null;
        for (occurrence, door, name, model) in cuts {
            let body = model.as_str().unwrap_or_default();
            let tool = hardware::world_name(&tree, &occurrence, body)
                .ok_or("a hinge model's copy was not found")?;
            if active != door {
                run("component.activate", json!({"component": door}))?;
                active = door.clone();
            }
            run(
                "solid.combine",
                json!({
                    "target": door, "tools": [tool], "operation": "cut",
                    "keep_tools": true, "name": name,
                }),
            )?;
        }
    }
    let board = params["material"].as_str().unwrap_or(default);
    if board != "none" {
        let bodies = summary["bodies"].as_array().into_iter().flatten();
        let (glass, bodies): (Vec<String>, Vec<String>) = bodies
            .filter_map(|b| b.as_str())
            .map(String::from)
            .partition(|b| fittings::is_glass(b));
        material::assign(run, board, &bodies)?;
        if !glass.is_empty() {
            material::assign(run, "Glass", &glass)?;
        }
    }
    // Back to where the user was working.
    let mut back = json!({"component": made["parent"]});
    if let Some(copy) = path.as_array().and_then(|path| path.last()) {
        back["occurrence"] = copy.clone();
        back["path"] = path.clone();
    }
    run("component.activate", back)?;
    Ok((summary, made))
}

/// Apply settings (the `rebuild` job, 0.48: no 30 s): each picked cabinet (a box or corner
/// cabinet), or every one with none picked (`all`), built again (`rebuild`) with the settings
/// where its values differ (`settings::apply`), or as it was made (`settings` false), each
/// reported as `_progress` (`control.progress` in the guest).
fn apply(
    params: &Value,
    stored: &Value,
    all: bool,
    settings: bool,
    run: Run,
) -> Result<Value, String> {
    let rebuild_anyway = params["rebuild_anyway"] == true;
    let design = run(
        "document.inspect",
        json!({"bodies": false, "timeline": false}),
    )?;
    let names_only = body_names(run)?;
    // The cabinets of the picked bodies: a board, or a hinge or slide model's copy (`HW hinge
    // (A:1/A Door:1/HW hinge:2)`, which measures do not show: the first name on its path).
    let bodies = match all {
        // every cabinet: its Side L
        true => (names_only["bodies"].as_array().into_iter().flatten())
            .filter_map(|b| b["name"].as_str().filter(|n| n.ends_with(" Side L")))
            .map(String::from)
            .collect(),
        false => select::picked(params, &design),
    };
    // as the dialog hook says it (`select::applies_to`)
    let cabinets: Vec<String> = (names_only["bodies"].as_array().into_iter().flatten())
        .filter_map(|b| b["name"].as_str()?.strip_suffix(" Side L"))
        .map(kit::prefix)
        .collect();
    let (names, skipped) = select::cabinets_of(&cabinets, &bodies, false);
    let mut skipped: Vec<Value> = (skipped.into_iter())
        .map(|body| json!({"picked": body, "why": "not part of a cabinet"}))
        .collect();
    // Measured only what is built again: its boards' materials, and its panels.
    let measure = measured(names_only, &names, run)?;
    let mut todo = Vec::new();
    // The bases these cabinets stand on: each made again at the end (#198), so its frame
    // follows a cabinet that changed size, whether or not the settings change the cabinet.
    let tree = run("component.list", json!({}))?;
    let mut rebased: Vec<String> = Vec::new();
    // the worktops whose torsion box (#380) is among them: each made again at the end
    let mut retopped: Vec<String> = Vec::new();
    let components: Vec<&str> = (tree["components"].as_array().into_iter().flatten())
        .filter_map(|c| c["name"].as_str())
        .collect();
    for name in names {
        let about = run("component.metadata", json!({"component": name}))?;
        // on a base (#281): Apply settings gives it no plinth
        let on_base = reached_base(&about, &tree, run);
        if let Some(base) = on_base.clone().filter(|b| !rebased.contains(b)) {
            rebased.push(base);
        }
        let ours = &about["metadata"][edit::KEY];
        let Some(entry) = ours["entry"]
            .as_str()
            .filter(|e| matches!(*e, "cabinet" | "corner"))
        else {
            // a worktop's torsion box (#380): its worktop made again with the settings, at
            // the end; as made, it is left as it is
            let side = format!("{name} Side L");
            // its worktop: the first owner by name that remembers being a worktop
            let mut top = None;
            for owner in worktop::owners(&side, &components) {
                let about = run("component.metadata", json!({"component": owner}))?;
                if about["metadata"][edit::KEY]["entry"] == "worktop" {
                    top = Some(owner);
                    break;
                }
            }
            match (top, settings) {
                (Some(top), true) => {
                    if !retopped.iter().any(|r| r == top) {
                        retopped.push(top.to_string());
                    }
                }
                (Some(_), false) => skipped.push(
                    json!({"cabinet": name, "why": "a worktop's torsion box: it takes the settings, not as made"}),
                ),
                _ => skipped.push(json!({"cabinet": name, "why": "not a box or corner cabinet"})),
            }
            continue;
        };
        let entry = entry.to_string();
        let (_, mut base) = edit::merge(ours, &json!({}), &design)?;
        // off the base it was lowered for (#303): its own height back
        let left = on_base.is_none() && base::fitted(&mut base, 0.0, false);
        match settings {
            false => todo.push((name, about, entry, base, vec![])),
            true => match settings::apply(&entry, &base, stored, on_base.is_some()) {
                Some((params, changed)) => todo.push((name, about, entry, params, changed)),
                // along a line: built again all the same, to read the line again
                None if along(&base) => todo.push((name, about, entry, base, vec!["line".into()])),
                None if left => todo.push((name, about, entry, base, vec!["height".into()])),
                None => skipped.push(json!({"cabinet": name, "why": "already has these settings"})),
            },
        }
    }
    // one along an edge or face of another body (another cabinet's) goes after the rest, so it
    // reads that cabinet as built again
    todo.sort_by_key(|(name, _, _, params, _)| {
        let mine = format!("{name} ");
        let body = |f: &str| params[f][0]["body"].as_str().map(|b| !b.starts_with(&mine));
        ["line", "height_line", "depth_line"]
            .iter()
            .any(|f| body(f) == Some(true))
    });
    // What building each again would throw away, every cabinet checked before any of them is
    // deleted: nothing is built when one would lose what Woodwork did not make and Rebuild
    // anyway is not ticked.
    let timeline = run(
        "document.inspect",
        json!({"bodies": false, "timeline": "summary"}),
    )?;
    let mut losses: Vec<(String, Value)> = Vec::new();
    for (name, _, entry, params, _) in &todo {
        // the sizes a rebuild settles, so the check builds the cabinet a rebuild would (the
        // build below settles again: a line on a cabinet built earlier in this run is read
        // then, where it stands)
        let (ready, _) = settle(entry, params, &design, run)?;
        let theirs = lost(name, entry, &ready, &timeline, run)?;
        if anything_lost(&theirs) {
            losses.push((name.clone(), theirs));
        }
    }
    if !losses.is_empty() && !rebuild_anyway {
        let each: Vec<String> = losses
            .iter()
            .map(|(name, found)| format!("`{name}`: {}", lost_parts(found)))
            .collect();
        return Err(format!(
            "Apply settings would lose what Woodwork did not make: {}. Tick Rebuild anyway to build them again without them, or move them out of the cabinets first.",
            each.join("; ")
        ));
    }
    let (mut applied, mut changes, mut lines) = (Vec::new(), Map::new(), Map::new());
    let mut lost_any: Map<String, Value> = Map::new();
    // an extra an Edit drops from a cabinet's list, reported here as Edit reports it
    let mut extras_dropped: Vec<Value> = Vec::new();
    // the bases made again at the end are steps too: a base (and the worktops on it) takes
    // as long as several cabinets
    let rebuilt = todo.len();
    let count = rebuilt + rebased.len();
    for (i, (name, about, entry, params, changed)) in todo.into_iter().enumerate() {
        let message = format!("{name} ({} of {count})", i + 1);
        run(
            "_progress",
            json!({"fraction": i as f64 / count as f64, "message": message}),
        )?;
        let design = run(
            "document.inspect",
            json!({"bodies": false, "timeline": false}),
        )?;
        // A cabinet the new settings would make unbuildable (a height off the runners' grid,
        // #259) refuses the run, and says which cabinet. Nothing is left half applied: one run
        // is one undo step and the platform discards a failed one, the deletes in it too
        // (`docs/dev/plugin-platform.md`).
        let built = rebuild(
            &name, &about, &entry, &params, None, &design, &measure, true, run,
        )
        .map_err(|why| format!("{name}: {why}"))?;
        // along a line: what it read, or why it was left where it stood
        if let Some(said) = built["line"].as_str() {
            lines.insert(name.clone(), json!(said));
        }
        if let Some(base) = built["rebase"]
            .as_str()
            .filter(|b| !rebased.iter().any(|r| r == b))
        {
            rebased.push(base.to_string());
        }
        extras_dropped.extend(
            built["extras_dropped"]
                .as_array()
                .into_iter()
                .flatten()
                .cloned(),
        );
        changes.insert(name.clone(), json!(changed));
        applied.push(name);
    }
    // The bases, made again under their cabinets with what they remember (#215, #198): as Base
    // run again by its name, nothing picked, so a frame follows a resize and a line.
    let count = count.max(rebuilt + rebased.len());
    for (i, base) in rebased.iter().enumerate() {
        let message = format!("{base} ({} of {count})", rebuilt + i + 1);
        let fraction = (rebuilt + i) as f64 / count as f64;
        run(
            "_progress",
            json!({"fraction": fraction, "message": message}),
        )?;
        let about = run("component.metadata", json!({"component": base}))?;
        let mut again = about["metadata"][edit::KEY]["params"].clone();
        again["name"] = json!(base);
        again["selection"] = json!([]);
        // Rebuild anyway is the run's tick (#297): the base may rebuild the cabinets that
        // stand on it without what they hold
        again["rebuild_anyway"] = json!(rebuild_anyway);
        run("select.clear", json!({}))?;
        let summary = execute("base", &again, run)?;
        // what the base's own rebuilds lost
        if let Some(lost) = summary["lost"].as_object() {
            for (name, found) in lost {
                losses.push((name.clone(), found.clone()));
            }
        }
    }
    // A torsion box's worktop, as Worktop run again by its name: with the joinery and Panel
    // thickness of the settings (#380).
    for (i, top) in retopped.iter().enumerate() {
        let fraction = (count + i) as f64 / (count + retopped.len()) as f64;
        run("_progress", json!({"fraction": fraction, "message": top}))?;
        run("select.clear", json!({}))?;
        let again = json!({"name": top, "_remake": true, "selection": []});
        execute("worktop", &again, run)?;
        applied.push(top.clone());
    }
    let with = if settings {
        "with the settings"
    } else {
        "as they were made"
    };
    let mut message = format!("{} cabinets built again {with}", applied.len());
    if !skipped.is_empty() {
        message += &format!("; {} skipped (see skipped)", skipped.len());
    }
    if !losses.is_empty() {
        let counts: Vec<Value> = losses.iter().map(|(_, found)| found.clone()).collect();
        message += &format!("; lost {}", lost_message(&counts));
    }
    if !extras_dropped.is_empty() {
        message += &format!(
            "; {} add-ons dropped (see extras_dropped)",
            extras_dropped.len()
        );
    }
    let mut reply = json!({"applied": applied, "changed": changes, "lines": lines, "skipped": skipped,
        "extras_dropped": extras_dropped, "message": message});
    for (name, found) in losses {
        lost_any.insert(name, found);
    }
    if !lost_any.is_empty() {
        reply["lost"] = Value::Object(lost_any);
    }
    Ok(reply)
}

/// Where `rebuild` replays a remembered extra: an end panel or filler is made in the cabinet's
/// own frame, before the cabinet is placed, as it was made; connector bolts need the cabinets
/// where they stand, after the cabinet is placed and linked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Before,
    After,
}

/// What replaying one remembered extra did.
enum Replayed {
    /// Replayed, and still in the cabinet's list: the bodies it made.
    Kept(Vec<String>),
    /// Not this stage's: the other one replays it.
    Later,
    /// Dropped from the list, and the reply says why: fewer than two of its cabinets are left,
    /// none touches any more, a side is too thin for a counterbored bolt, or the pattern would
    /// miss the holes the other cabinets still have. Reported, not refused, so the Edit still
    /// builds.
    Dropped(String),
}

/// Replays one of the add-ons a cabinet remembers (`edit::extras`): an end panel or filler made
/// again by `panel`, only while its board was still there (`parts`), or connector bolts over
/// the cabinets it remembers that still exist, cutting only the holes the timeline lacks.
/// `was_tree` lists the components as they stood before the cabinet was built again, for the
/// holes it had (#382).
fn replay(
    name: &str,
    extra: &Value,
    parts: &[String],
    was_tree: &Value,
    stage: Stage,
    run: Run,
) -> Result<Replayed, String> {
    match (extra["entry"].as_str().unwrap_or_default(), stage) {
        ("panel", Stage::Before) => {
            let p = &extra["params"];
            if !parts.contains(&panel::body(name, p)) {
                return Ok(Replayed::Kept(Vec::new()));
            }
            let bodies = panel(name, p, &Value::Null, run)?;
            Ok(Replayed::Kept(bodies))
        }
        ("bolts", Stage::After) => {
            let all: Vec<String> = (extra["params"]["cabinets"].as_array().into_iter().flatten())
                .filter_map(|c| c.as_str().map(String::from))
                .collect();
            let others: Vec<String> = all.iter().filter(|c| *c != name).cloned().collect();
            let why = format!("bolts with {}: no longer touching", others.join(", "));
            let tree = run("component.list", json!({}))?;
            let live: Vec<String> = all.iter().filter(|c| in_tree(&tree, c)).cloned().collect();
            if live.len() < 2 || !live.iter().any(|c| c == name) {
                return Ok(Replayed::Dropped(why));
            }
            let now = measured(body_names(run)?, &live, run)?;
            // A side too thin for a counterbored bolt refuses `base::bolts`: the entry leaves the
            // list with that reason, so the Edit or Apply settings still builds (#299).
            let holes = match base::bolts(&now, &live) {
                Ok(holes) => holes,
                Err(why) => return Ok(Replayed::Dropped(why)),
            };
            if holes.is_empty() {
                return Ok(Replayed::Dropped(why));
            }
            let had = timeline_names(run)?;
            let cuts = bolt_cuts(&holes);
            // The cabinets that were bolted still have their holes where they were drilled: a
            // hole here that no longer meets one of theirs is not cut, and the entry leaves the
            // list (#382). Where none of them is left, both sides get this pattern, which lines
            // up by itself. Only this cabinet's own pairs count: a pattern between the others
            // does not keep an entry for a cabinet that touches none of them.
            let mut mine = false;
            for other in live.iter().filter(|c| *c != name) {
                let pair = [name.to_string(), other.clone()];
                let new = base::bolts(&now, &pair).unwrap_or_default();
                if new.is_empty() {
                    continue;
                }
                mine = true;
                let there = bolt_cuts(&new);
                if !there.iter().any(|(feature, ..)| had.contains(feature)) {
                    continue;
                }
                // That cabinet was turned since the holes were drilled, so where its holes are
                // cannot be told: without it there is no telling whether a hole cut now would
                // meet them, so it is not cut.
                if turned(other, was_tree, &tree) {
                    let why = format!("bolts with {other}: the old holes cannot be located");
                    return Ok(Replayed::Dropped(why));
                }
                // The holes that cabinet still has are read from its board: a pattern that does
                // not meet them is not cut. A cabinet whose size was changed before the Edit
                // (in Parameters) leaves them where they were drilled, and a pattern of the
                // overlap now would miss them (#382).
                if !meets_their_holes(&new, other, run)? {
                    let why = format!(
                        "bolts with {other}: the overlap changed, the holes would not line up"
                    );
                    return Ok(Replayed::Dropped(why));
                }
            }
            if !mine {
                return Ok(Replayed::Dropped(why));
            }
            cut_world(&now, &cuts, &had, Vec::new(), run)?;
            Ok(Replayed::Kept(Vec::new()))
        }
        _ => Ok(Replayed::Later),
    }
}

/// The sizes a rebuild settles before its builder runs: a cabinet sized by its drawers' inside
/// gets its outside from them, or outside sizing when it has no drawers.
fn sized(entry: &str, params: &mut Value) -> Result<(), String> {
    if entry == "cabinet" && params["sizing"] == "drawer" {
        match params["drawers"].as_f64().unwrap_or(0.0) > 0.0 {
            true => cabinet::from_drawers(params)?,
            false => params["sizing"] = json!("outside"),
        }
    }
    Ok(())
}

/// The parameters a rebuild builds from (#297): its drawers' outside (`sized`), and the line it
/// stands on read again. The loss check uses these too, so the cabinet it builds is the one the
/// rebuild builds. `found` is what the line read, or why it could not be read: a rebuild leaves
/// the cabinet where it stands for that.
fn settle(entry: &str, params: &Value, design: &Value, run: Run) -> Result<(Value, Found), String> {
    let mut params = params.clone();
    sized(entry, &mut params)?;
    // Along a line: read it again (Apply settings follows an edge or an undimensioned line so).
    // A line that can no longer be read leaves the cabinet where it stands, and says why.
    let found = match along(&params) {
        true => Some(along_line(&mut params, design, run)),
        false => None,
    };
    Ok((params, found))
}

/// What reading a cabinet's line gave, or why it could not be read (`along_line`'s): a rebuild
/// leaves the cabinet standing for an error, not for a line.
type Found = Option<Result<(line::Line, [f64; 2], String), String>>;

/// What building the cabinet `name` again would throw away: the features and bodies in its own
/// component that its builder (`build(entry, params)`) would not make again. `params` are the
/// ones a rebuild settles (`settle`), so the check builds the cabinet the rebuild will. `design`
/// is `document.inspect`'s reply with `timeline: "summary"`, read before anything is deleted.
/// Nothing is changed: the builder only returns its commands.
///
/// The check lists, it does not validate: a builder that refuses the settled parameters may build
/// after a cabinet this run rebuilds first has its new size (a height read from its edge), so
/// what is not Woodwork's by name is listed as lost and the rebuild itself refuses what still
/// cannot be built, before its component is deleted.
///
/// A name that starts with `<cabinet> ` is Woodwork's own and is not compared: the counts rename
/// its parts (`A Door`, `A Door L` and `A Door R`; `A Side R hinge plate 2.1`), so an exact
/// comparison would list its own hinges on every change of them. The end panels and fillers a
/// rebuild makes again, the frame screws Base drills and the connector bolts #299 will replay are
/// among those names. What another entry cut under its own name is compared, and listed until
/// that entry is run again: a Worktop's tool station cuts `<worktop> tool opening in <cabinet>`
/// into the cabinet's top, and a rebuild makes the top whole. A door's or a drawer's own
/// component is not read for the same reason, and a feature the user adds there is not listed.
fn lost(
    name: &str,
    entry: &str,
    params: &Value,
    design: &Value,
    run: Run,
) -> Result<Value, String> {
    let tree = run("component.list", json!({}))?;
    let mine = tree["components"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["name"] == name);
    // the features, sketches and axes of the component, as the timeline has them
    let mut theirs: Vec<String> = Vec::new();
    let mut bodies: Vec<String> = Vec::new();
    if let Some(component) = mine {
        for key in ["features", "sketches", "construction"] {
            for feature in component[key].as_array().into_iter().flatten() {
                if let Some(feature) = feature.as_str() {
                    if !theirs.iter().any(|f| f == feature) {
                        theirs.push(feature.to_string());
                    }
                }
            }
        }
        for body in component["bodies"].as_array().into_iter().flatten() {
            if let Some(body) = body.as_str() {
                if !bodies.iter().any(|b| b == body) {
                    bodies.push(body.to_string());
                }
            }
        }
    }
    // Woodwork names its own parts `<cabinet> <part>`, and the counts rename some of them
    // (`A Door`, `A Door L` and `A Door R`; `A Side R hinge plate 2.1`), so they are left out:
    // a name the build does not make this time is not the user's. What the user adds is named
    // by the app (`Fillet 1`, `Body 7`, `Hole 2`) and has no such prefix.
    let own = |part: &String| part == name || part.starts_with(&format!("{name} "));
    theirs.retain(|part| !own(part));
    bodies.retain(|part| !own(part));
    // the timeline's order is the order they were made in, and reads best; any name the summary
    // lacks (a feature the app does not list) comes after, as the component has it
    let mut features: Vec<String> = (design["timeline"].as_array().into_iter().flatten())
        .filter_map(|f| f["name"].as_str())
        .filter(|name| theirs.iter().any(|t| t == name))
        .map(String::from)
        .collect();
    for feature in theirs {
        if !features.contains(&feature) {
            features.push(feature);
        }
    }
    // what the rebuild makes again, from the builder it will run, with the sizes it settles
    let (commands, summary) = match build(entry, params) {
        Ok(built) => built,
        // A builder that refuses here may build once another cabinet this run rebuilds has its
        // new size (a height read from its edge). There is then no list of what it would make,
        // so what is not Woodwork's by name is what it would lose; a cabinet that still cannot
        // be built is refused by the rebuild, before its component is deleted.
        Err(_) => {
            return Ok(json!({
                "features": features,
                "bodies": bodies,
            }))
        }
    };
    let mut made: Vec<String> = (commands.iter())
        .filter_map(|(_, args)| args["name"].as_str().map(String::from))
        .collect();
    made.extend(
        (summary["bodies"].as_array().into_iter().flatten())
            .filter_map(|b| b.as_str().map(String::from)),
    );
    Ok(json!({
        "features": edit::lost(&made, &features),
        "bodies": edit::lost(&made, &bodies),
    }))
}

/// Whether a `lost` reply has anything in it.
fn anything_lost(lost: &Value) -> bool {
    ["features", "bodies"]
        .iter()
        .any(|key| lost[key].as_array().is_some_and(|names| !names.is_empty()))
}

/// One cabinet's losses as a refusal names them: "features `A`, `B`; bodies `C`".
fn lost_parts(lost: &Value) -> String {
    let quoted = |key: &str| -> Vec<String> {
        (lost[key].as_array().into_iter().flatten())
            .filter_map(|name| name.as_str().map(|name| format!("`{name}`")))
            .collect()
    };
    let mut parts = Vec::new();
    for (key, what) in [("features", "features"), ("bodies", "bodies")] {
        let names = quoted(key);
        if !names.is_empty() {
            parts.push(format!("{what} {}", names.join(", ")));
        }
    }
    parts.join("; ")
}

/// How many features and bodies a run lost, as its message says it: "2 features and 1 body you
/// added".
fn lost_message(lost: &[Value]) -> String {
    let count = |key: &str| -> usize {
        lost.iter()
            .map(|one| one[key].as_array().map_or(0, Vec::len))
            .sum()
    };
    let (features, bodies) = (count("features"), count("bodies"));
    let plural =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    match (features, bodies) {
        (0, 0) => String::new(),
        (0, bodies) => format!("{} you added", plural(bodies, "body", "bodies")),
        (features, 0) => format!("{} you added", plural(features, "feature", "features")),
        (features, bodies) => format!(
            "{} and {} you added",
            plural(features, "feature", "features"),
            plural(bodies, "body", "bodies")
        ),
    }
}

/// Builds the cabinet `name` again from `params` (`edit::merge`'s), where it stands: the same
/// name, place, links, the materials of the boards that had another than the rest, and the
/// add-ons it remembers (`extras`): its panels and its connector bolts. `about` is its
/// `component.metadata`, `design` and `measure` read before. `found` is the line `settle` read, when the caller settled the parameters for its check too (Edit); with
/// `None`, `rebuild` settles them now (Apply settings, where a line may be on a cabinet built
/// earlier in the run). The builder validates before the component is deleted, so a cabinet that
/// cannot be built is left standing. Edit, and Apply settings.
#[allow(clippy::too_many_arguments)]
fn rebuild(
    name: &str,
    about: &Value,
    entry: &str,
    params: &Value,
    found: Option<Found>,
    design: &Value,
    measure: &Value,
    follow_line: bool,
    run: Run,
) -> Result<Value, String> {
    let name = name.to_string();
    let (params, found) = match found {
        Some(found) => (params.clone(), found),
        None => settle(entry, params, design, run)?,
    };
    let params = &params;
    let tree = run("component.list", json!({}))?;
    let (parent, matrix, grounded) = edit::placement(&tree, &name)?;
    let materials = edit::materials(measure, &select::parts(measure, &name));
    // The cabinets held to this one lose their link with it: found now, held again after.
    let joints = run("joint.list", json!({}))?;
    let hanging = edit::hanging(&tree, &joints, &name);
    // On a base (#215) that is still there, the base holds it: it goes back where it
    // stood and is held to the base again; a line still sets its width and height, not where it
    // stands.
    let was = &about["metadata"][edit::KEY]["link"];
    let base = live_base(about, &tree);
    // Apply settings (`follow_line`): a cabinet on a base along a line goes back onto its line,
    // on the floor, and Apply settings makes its base again under it (`rebase`), so the base
    // follows the line and the cabinet rides on it.
    let read = found.as_ref().is_some_and(|f| f.is_ok());
    let (base, rebase) = on_base_or_line(base, follow_line, read);
    // (a line that could not be read is kept: the reply says why, the base still holds it)
    let found = found.filter(|f| base.is_none() || f.is_err());
    // A builder that refuses must not take the cabinet with it: validated before the delete
    build(entry, params)?;
    run("component.activate", json!({"component": parent}))?;
    let gone = run("component.delete", json!({"component": name}))?;
    let (mut summary, made) = make(entry, params, design, run)?;
    // The drawer builder (#393) says the stack it made, from the values built with.
    if let Some(said) = params.get("_stacked") {
        let said = said.as_str().unwrap_or_default();
        summary["message"] = json!(format!("{}{said}", cabinet::stack_message(params)?));
    }
    // A stack fitted to a changed room says what changed (#393).
    if let Some(fit) = summary["drawers"].as_str().map(String::from) {
        let said = summary["message"]
            .as_str()
            .map_or(String::new(), |m| format!("{m} "));
        summary["message"] = json!(format!("{said}{fit}"));
    }
    // What other entries made on it (`extras`), replayed in list order: a panel before it is
    // placed, connector bolts at the end, in the world.
    let extras = edit::extras(&about["metadata"][edit::KEY]);
    let mut kept = vec![true; extras.len()];
    let mut dropped: Vec<String> = Vec::new();
    let parts = select::parts(measure, &name);
    for (i, extra) in extras.iter().enumerate() {
        match replay(&name, extra, &parts, &tree, Stage::Before, run)? {
            Replayed::Kept(bodies) => {
                if let Some(all) = summary["bodies"].as_array_mut() {
                    all.extend(bodies.into_iter().map(Value::from));
                }
            }
            Replayed::Dropped(why) => {
                kept[i] = false;
                dropped.push(why);
            }
            Replayed::Later => {}
        }
    }
    // Boards that had another material than the rest get it back.
    for (material, bodies) in materials {
        let still: Vec<&String> = (bodies.iter())
            .filter(|b| {
                summary["bodies"]
                    .as_array()
                    .is_some_and(|all| all.contains(&json!(b)))
            })
            .collect();
        if !still.is_empty() {
            run(
                "material.assign",
                json!({"bodies": still, "material": material}),
            )?;
        }
    }
    let mut placed = false;
    match found {
        Some(Ok(found)) => {
            place_along(&made["occurrence"], &mut summary, params, &found, run)?;
            placed = true;
        }
        Some(Err(why)) => summary["line"] = json!(format!("{why}: left where it stood")),
        None => {}
    }
    if !placed {
        run(
            "occurrence.move",
            json!({"occurrence": made["occurrence"], "to_matrix": matrix, "move_grounded": true}),
        )?;
    }
    // Held again to the cabinet it stood against, when that is still there; and the
    // cabinets that were held to it, to the new one.
    let stands = |matrix: &Value| [0, 1, 2].map(|i| matrix[i][3].as_f64().unwrap_or(0.0));
    // This cabinet and the one it was held to: what the links read.
    let mut linked = vec![name.clone()];
    linked.extend(was["to"].as_str().map(String::from));
    let measure = measured(body_names(run)?, &linked, run)?;
    let mut held = false;
    if let Some(base) = base {
        on_base(base, &name, run)?;
        held = true;
    } else if let (Some(to), Some(place)) = (was["to"].as_str(), was["place"].as_str()) {
        if let Ok(other) = select::named(&measure, to) {
            held = link(&other, place, &name, stands(&matrix), run)?;
        }
    }
    if !held && !placed {
        run(
            "occurrence.ground",
            json!({"occurrence": made["occurrence"], "grounded": grounded}),
        )?;
    }
    for other in hanging {
        let this = select::named(&measure, &name)?;
        let about = run("component.metadata", json!({"component": other}))?;
        let place = about["metadata"][edit::KEY]["link"]["place"].as_str();
        let (_, matrix, _) = edit::placement(&tree, &other)?;
        let held = match place {
            Some(place) => link(&this, place, &other, stands(&matrix), run)?,
            None => false,
        };
        if !held {
            run(
                "occurrence.ground",
                json!({"occurrence": format!("{other}:1"), "grounded": true}),
            )?;
        }
    }
    if let Some(base) = rebase {
        summary["rebase"] = json!(base);
    }
    // The add-ons that need the cabinet in the world: connector bolts, over the cabinets still
    // there. One whose cabinets are gone or apart leaves the list.
    for (i, extra) in extras.iter().enumerate() {
        if let Replayed::Dropped(why) = replay(&name, extra, &parts, &tree, Stage::After, run)? {
            kept[i] = false;
            dropped.push(why);
        }
    }
    // What it remembered goes back on the new component, without the extras that are dropped.
    if !extras.is_empty() {
        let about = run("component.metadata", json!({"component": &name}))?;
        let mut ours = about["metadata"][edit::KEY].clone();
        if ours.is_object() {
            let all: Vec<Value> = (extras.iter().zip(&kept))
                .filter(|(_, kept)| **kept)
                .map(|(extra, _)| extra.clone())
                .collect();
            ours["extras"] = json!(all);
            if let Some(all) = ours.as_object_mut() {
                all.remove("panels");
            }
            run(
                "component.metadata.set",
                json!({"component": &name, "values": { edit::KEY: ours }}),
            )?;
        }
    }
    if !dropped.is_empty() {
        summary["extras_dropped"] = json!(dropped);
    }
    // Back to where the user was working, unless that was inside the old cabinet.
    let inside = gone["deleted"]
        .as_array()
        .is_some_and(|ids| ids.contains(&tree["active"]));
    if !inside {
        run("component.activate", json!({"component": tree["active"]}))?;
    }
    Ok(summary)
}

/// Holds a cabinet that was placed against another to that one, with a rigid joint whose
/// distance is an expression over the two cabinets' parameters: when either changes size the
/// placed one keeps standing against its neighbour, and what is placed against it in turn
/// follows. `at` is where the placed cabinet's origin is now. Notes the link on its component,
/// so Edit can make it again. False when the other cabinet has no such parameter.
// ponytail: only the distance follows. A cabinet that is made deeper than its neighbour
// afterwards keeps its middle where it was, so the backs are no longer flush: the joint's
// sideways offsets are worked out once. A second joint cannot hold the same two parts.
fn link(
    other: &select::Cabinet,
    place: &str,
    name: &str,
    at: [f64; 3],
    run: Run,
) -> Result<bool, String> {
    let design = run(
        "document.inspect",
        json!({"bodies": false, "timeline": "summary"}),
    )?;
    // Beside it: the two cabinets' seats, their corners at the wall, are held together. That
    // follows a change of width or depth of either, and of a corner cabinet's return.
    let has = |seat: &str| {
        let features = design["timeline"].as_array().into_iter().flatten();
        features.into_iter().any(|feature| feature["name"] == seat)
    };
    let (theirs, ours) = match place {
        "right" => ("R", "L"),
        _ => ("L", "R"),
    };
    // At the end of a corner cabinet's return the placed cabinet stands a quarter turned.
    let against = [(false, 0), (true, if place == "right" { -90 } else { 90 })];
    let seats = (against.into_iter())
        .map(|(end, turn)| (kit::seat(&other.name, theirs, end), turn))
        .find(|(seat, _)| has(seat));
    let own = kit::seat(name, ours, false);
    if let (Some((seat, turn)), true, true) = (seats, has(&own), place != "above") {
        let joint = format!("{name} link");
        let mut args = json!({
            "type": "revolute", "name": joint, "quiet": true,
            "a": {"occurrence": format!("{}:1", other.name), "axis": seat},
            "b": {"occurrence": format!("{name}:1"), "axis": own},
        });
        if turn != 0 {
            args["angle"] = json!(format!("{turn} deg"));
        }
        run("joint.create", args)?;
        // A hinge that does not turn: the joint the app has between two axes.
        run("joint.limits", json!({"joint": joint, "min": 0, "max": 0}))?;
        return noted(other, place, name, run);
    }
    let value = |id: &str| {
        let all = design["params"].as_array().into_iter().flatten();
        let found = all.into_iter().find(|p| p["name"] == id);
        found.and_then(|p| p["value"].as_f64())
    };
    let (toward, size) = other.toward(place);
    let (theirs, ours) = (
        format!("{}_{size}", kit::prefix(&other.name)),
        format!("{}_width", kit::prefix(name)),
    );
    let (offset, gap) = match (place, value(&theirs), value(&ours)) {
        ("above", Some(height), _) => (theirs, height),
        (_, Some(a), Some(b)) if place != "above" => {
            (format!("{theirs}/2 + {ours}/2"), (a + b) / 2.0)
        }
        _ => return Ok(false),
    };
    // Both frames are given where the cabinets stand: the placed one's at its origin, the
    // other's that distance back, with the same directions, so nothing moves now.
    let from: Vec<f64> = (0..3).map(|i| at[i] - toward[i] * gap).collect();
    let x = if place == "above" {
        [1, 0, 0]
    } else {
        [0, 0, 1]
    };
    let frame = |cabinet: &str, origin: &[f64]| {
        json!({
            "occurrence": format!("{cabinet}:1"),
            "frame": {"origin": origin, "z": toward, "x": x},
        })
    };
    run(
        "joint.create",
        json!({
            "type": "rigid", "name": format!("{name} link"), "flip": true, "offset": offset,
            "a": frame(&other.name, &from), "b": frame(name, &at), "quiet": true,
        }),
    )?;
    noted(other, place, name, run)
}

/// Whether the component `name` is still in the design (`component.list`'s `tree`).
fn in_tree(tree: &Value, name: &str) -> bool {
    tree["components"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|c| c["name"] == name)
}

/// The base a cabinet's `component.metadata` (`about`) notes it is held to, when that
/// base is still in the design (`component.list`'s `tree`): then the base places it (#215).
fn live_base<'a>(about: &'a Value, tree: &Value) -> Option<&'a str> {
    let was = &about["metadata"][edit::KEY]["link"];
    let base = was["to"].as_str().filter(|_| was["place"] == "base")?;
    in_tree(tree, base).then_some(base)
}

/// The live base a cabinet stands on, held to it directly or through the cabinets it is
/// placed against (a `right` link to a neighbour that is on the base): its own note first
/// (`about`), then each neighbour's, stopping on a loop. For making the base again (#198), not
/// for holding a cabinet, which `live_base` does.
fn reached_base(about: &Value, tree: &Value, run: Run) -> Option<String> {
    let mut about = about.clone();
    let mut seen: Vec<String> = Vec::new();
    loop {
        if let Some(base) = live_base(&about, tree) {
            return Some(base.to_string());
        }
        let to = about["metadata"][edit::KEY]["link"]["to"]
            .as_str()?
            .to_string();
        // A component that is gone (#359): the chain ends here, with no base. The app must
        // not be asked for its metadata: it keeps the first failed command of a run and
        // fails the whole run at the end.
        if !in_tree(tree, &to) {
            return None;
        }
        if seen.contains(&to) {
            return None;
        }
        seen.push(to.clone());
        about = run("component.metadata", json!({"component": to})).ok()?;
    }
}

/// Who places a cabinet on the live base `base` in `rebuild`: the base (held to it again), or,
/// in Apply settings (`follow_line`) with its line read, the line, and then the base is made
/// again under it (the second). Neither without a base.
fn on_base_or_line(
    base: Option<&str>,
    follow_line: bool,
    read: bool,
) -> (Option<&str>, Option<&str>) {
    match follow_line && read {
        true => (None, base),
        false => (base, None),
    }
}

/// Before the base `base` is made again: the cabinets it holds lose their links with it, so
/// they are grounded where they stand and go up or down to the new frame as any grounded one.
fn release(base: &str, tree: &Value, run: Run) -> Result<(), String> {
    for cabinet in edit::hanging(tree, &run("joint.list", json!({}))?, base) {
        run(
            "occurrence.ground",
            json!({"occurrence": format!("{cabinet}:1"), "grounded": true}),
        )?;
    }
    Ok(())
}

/// Holds the cabinet `name` to the base `base` where it stands, with a rigid link
/// `<name> link` like a cabinet's on top of another, and notes it (`place: base`), so Edit makes
/// it again (#215). The cabinet is not grounded then: it rides on the base.
fn on_base(base: &str, name: &str, run: Run) -> Result<(), String> {
    let tree = run("component.list", json!({}))?;
    let (_, matrix, _) = edit::placement(&tree, name)?;
    let at = [0, 1, 2].map(|i| matrix[i][3].as_f64().unwrap_or(0.0));
    let frame = |occurrence: String| json!({"occurrence": occurrence, "frame": {"origin": at, "z": [0, 0, 1], "x": [1, 0, 0]}});
    run(
        "occurrence.ground",
        json!({"occurrence": format!("{name}:1"), "grounded": false}),
    )?;
    run(
        "joint.create",
        json!({
            "type": "rigid", "name": format!("{name} link"), "flip": true, "offset": "0 mm",
            "a": frame(format!("{base}:1")), "b": frame(format!("{name}:1")), "quiet": true,
        }),
    )?;
    let about = run("component.metadata", json!({"component": name}))?;
    let mut ours = about["metadata"][edit::KEY].clone();
    if ours.is_object() {
        ours["link"] = json!({"to": base, "place": "base"});
        run(
            "component.metadata.set",
            json!({"component": name, "values": { edit::KEY: ours }}),
        )?;
    }
    Ok(())
}

/// Notes a link on the placed cabinet's component, so Edit can make it again.
fn noted(other: &select::Cabinet, place: &str, name: &str, run: Run) -> Result<bool, String> {
    let about = run("component.metadata", json!({"component": name}))?;
    let mut ours = about["metadata"][edit::KEY].clone();
    if ours.is_object() {
        ours["link"] = json!({"to": other.name, "place": place});
        run(
            "component.metadata.set",
            json!({"component": name, "values": { edit::KEY: ours }}),
        )?;
    }
    Ok(true)
}

/// A cut at world coordinates (#198): its feature's name, the board it goes into, its box in the
/// world, and its diameter.
type WorldCut = (String, String, [[f64; 3]; 2], f64);

/// Every feature's name in the design's timeline.
fn timeline_names(run: Run) -> Result<Vec<String>, String> {
    let timeline = run(
        "document.inspect",
        json!({"bodies": false, "timeline": "summary"}),
    )?;
    Ok((timeline["timeline"].as_array().into_iter().flatten())
        .filter_map(|f| f["name"].as_str().map(String::from))
        .collect())
}

/// Each connector bolt's hole through both sides, named on each, and each side's counterbore
/// (#198, #260). The names do not depend on the pick order, so a run again finds them.
fn bolt_cuts(holes: &[base::Bolt]) -> Vec<WorldCut> {
    let mut wanted = Vec::new();
    for (sides, n, world, counterbores) in holes {
        for (k, (side, what)) in sides.iter().zip(["bolt", "hole"]).enumerate() {
            let other = &sides[1 - k];
            let bolt = format!("{side} connector {what} {n} to {other}");
            wanted.push((bolt, side.clone(), *world, base::BOLT_D));
            let bore = format!("{side} connector counterbore {n} to {other}");
            wanted.push((bore, side.clone(), counterbores[k], base::COUNTERBORE_D));
        }
    }
    wanted
}

/// Cuts each of `wanted` as a cylinder along its box's odd size (the one that is not its
/// diameter), in its cabinet's own component (`inside`), after the commands `cuts` already holds
/// for that cabinet; one whose name is in `had` (a run again) is left as it is.
// ponytail: a cut the cabinet does not remember: Edit cabinet makes its board whole again (run
// it again), and a cabinet moved away keeps its old holes.
fn cut_world(
    now: &Value,
    wanted: &[WorldCut],
    had: &[String],
    mut cuts: Vec<(String, Commands)>,
    run: Run,
) -> Result<(), String> {
    let tree = run("component.list", json!({}))?;
    for (feature, board, world, d) in wanted {
        let cabinet = select::owner(now, board).unwrap_or_default().to_string();
        if had.contains(feature) || cabinet.is_empty() {
            continue;
        }
        let (corner, size) = worktop::local(*world, &edit::placement(&tree, &cabinet)?.1);
        let off = |i: usize| (size[i] - d).abs();
        let along = (0..3)
            .max_by(|&a, &b| off(a).total_cmp(&off(b)))
            .unwrap_or(0);
        let base = [0, 1, 2].map(|i| corner[i] + if i == along { 0.0 } else { size[i] / 2.0 });
        let mut axis = [0, 0, 0];
        axis[along] = 1;
        let args = json!({
            "base": base.map(kit::mm), "axis": axis, "diameter": kit::mm(*d),
            "height": kit::mm(size[along]), "operation": "cut", "targets": [board],
            "name": feature,
        });
        match cuts.iter_mut().find(|c| c.0 == cabinet) {
            Some(c) => c.1.push(("solid.cylinder", args)),
            None => cuts.push((cabinet, vec![("solid.cylinder", args)])),
        }
    }
    for (cabinet, commands) in cuts {
        inside(&cabinet, commands, run)?;
    }
    Ok(())
}

/// Whether the cabinet `other` was turned between the two trees: a box only moves as a
/// whole while it is square to the axes, so a turn is the one way its holes are not where the
/// boards say.
fn turned(other: &str, was_tree: &Value, tree: &Value) -> bool {
    let at = |at: &Value| edit::placement(at, other).ok().map(|(_, matrix, _)| matrix);
    let (Some(old), Some(new)) = (at(was_tree), at(tree)) else {
        return true;
    };
    (0..3).any(|row| (0..3).any(|column| old[row][column] != new[row][column]))
}

/// Whether every hole of the pattern `new` meets a connector hole the cabinet `other` still
/// has: they are read from its board (`model.faces`). The pair is drilled on both sides when it
/// has none left, which lines up by itself.
fn meets_their_holes(new: &[base::Bolt], other: &str, run: Run) -> Result<bool, String> {
    let Some((sides, _, hole, _)) = new.first() else {
        return Ok(true);
    };
    // the axis the holes go along: the two axes across it are the ones they are placed on
    let span = |axis: usize| hole[1][axis] - hole[0][axis];
    let along = (0..3)
        .max_by(|&a, &b| span(a).total_cmp(&span(b)))
        .unwrap_or(0);
    let axes: Vec<usize> = (0..3).filter(|axis| *axis != along).collect();
    // the side of the other cabinet the holes go through
    let Some(board) = sides
        .iter()
        .find(|side| side.starts_with(&format!("{other} ")))
        .cloned()
    else {
        return Ok(true);
    };
    let faces = run("model.faces", json!({"body": board}))?;
    let theirs: Vec<(f64, f64)> = (faces["faces"].as_array().into_iter().flatten())
        .filter(|f| {
            (f["cylinder"]["radius"].as_f64().unwrap_or(0.0) - base::BOLT_D / 2.0).abs() < 0.01
        })
        .filter_map(|f| {
            let c: Vec<f64> = (f["centroid"].as_array().into_iter().flatten())
                .filter_map(|v| v.as_f64())
                .collect();
            (c.len() == 3).then_some((c[axes[0]], c[axes[1]]))
        })
        .collect();
    if theirs.is_empty() {
        return Ok(true);
    }
    let centre = |hole: &[[f64; 3]; 2], axis: usize| (hole[0][axis] + hole[1][axis]) / 2.0;
    // a tenth of a millimetre is below anything a change of the boxes makes
    Ok(new.iter().all(|(_, _, hole, _)| {
        let (o, z) = (centre(hole, axes[0]), centre(hole, axes[1]));
        theirs
            .iter()
            .any(|(x, y)| (x - o).abs() < 0.1 && (y - z).abs() < 0.1)
    }))
}

/// Runs `commands` with the cabinet `name`'s component active. In a plugin run the app shifts
/// a hole's or a box's position by where the component stands, so a cabinet that has been
/// moved or turned is worked on at the origin, square, and put back.
fn inside(name: &str, commands: Commands, run: Run) -> Result<(), String> {
    let tree = run("component.list", json!({}))?;
    let before = tree["active"].clone();
    // ponytail: this leaves a cabinet that is not held to another grounded, as the cabinet
    // entry made it, also if the user had freed it since.
    let occurrence = format!("{name}:1");
    let (_, placed, _) = edit::placement(&tree, name)?;
    let square = json!([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]]);
    let shift = |to: &Value, run: Run| {
        let moved = run(
            "occurrence.move",
            json!({"occurrence": occurrence, "to_matrix": to}),
        )?;
        // a joint to something else puts it straight back, and the holes would miss
        check(
            moved["reverted"] != true,
            "the cabinet is held by a joint and cannot be moved to the origin to work on it",
        )
    };
    let away = (0..3).any(|r| {
        (0..4).any(|c| {
            (placed[r][c].as_f64().unwrap_or(0.0) - square[r][c].as_f64().unwrap_or(0.0)).abs()
                > 1e-6
        })
    });
    // Any link holds the cabinet where it is, its own to the cabinet it stands against and
    // those of the cabinets that stand against it: all are put aside for the move. Without
    // one of its own it is grounded instead.
    let links = edit::links(&tree, &run("joint.list", json!({}))?, name);
    let held = links.iter().any(|link| link.1);
    let free = |free: bool, run: Run| -> Result<(), String> {
        for (link, _) in &links {
            run("joint.edit", json!({"joint": link, "suppressed": free}))?;
        }
        if !held {
            run(
                "occurrence.ground",
                json!({"occurrence": occurrence, "grounded": !free}),
            )?;
        }
        Ok(())
    };
    if away {
        free(true, run)?;
        shift(&square, run)?;
    }
    run("component.activate", json!({"component": name}))?;
    for (command, args) in commands {
        run(command, args)?;
    }
    run("component.activate", json!({"component": before}))?;
    if away {
        shift(&placed, run)?;
        free(false, run)?;
    }
    Ok(())
}

/// Makes a panel (`p`, its side settled) on a cabinet inside its component, gives it the
/// material of the cabinet's Side L, and adds it to the extras the cabinet remembers, so that
/// Edit makes it again. `measure` is `inspect.measure`'s reply from before (null in Edit, which
/// gives the materials back itself). Returns its bodies.
fn panel(cabinet: &str, p: &Value, measure: &Value, run: Run) -> Result<Vec<String>, String> {
    let design = run(
        "document.inspect",
        json!({"bodies": false, "timeline": false}),
    )?;
    let about = run("component.metadata", json!({"component": cabinet}))?;
    let ours = about["metadata"][edit::KEY].clone();
    let parts = select::parts(measure, cabinet);
    let (commands, record, bodies) = panel::build(p, cabinet, &ours, &parts, &design)?;
    inside(cabinet, commands, run)?;
    let side = format!("{cabinet} Side L");
    let all = measure["bodies"].as_array().into_iter().flatten();
    let board = all.into_iter().find(|b| b["name"] == side.as_str());
    if let Some(material) = board.and_then(|b| b["material"].as_str()) {
        if material != "Default" {
            run(
                "material.assign",
                json!({"bodies": bodies, "material": material}),
            )?;
        }
    }
    // One of the same side whose boards were deleted is replaced.
    let ours = with_extra(&ours, &json!({"entry": "panel", "params": record}));
    run(
        "component.metadata.set",
        json!({"component": cabinet, "values": { edit::KEY: ours }}),
    )?;
    Ok(bodies)
}

/// The cabinet's remembered values (`ours`) with `extra` added: one per entry and what it is on
/// — a panel's side, or the set of cabinets a bolts entry bolted — replacing the one it
/// repeats. An old `panels` list is turned into `extras` and goes.
fn with_extra(ours: &Value, extra: &Value) -> Value {
    let mut ours = ours.clone();
    let mut all = edit::extras(&ours);
    let repeats = |e: &Value| match (e["entry"].as_str(), extra["entry"].as_str()) {
        (Some("panel"), Some("panel")) => e["params"]["side"] == extra["params"]["side"],
        (Some("bolts"), Some("bolts")) => e["params"]["cabinets"] == extra["params"]["cabinets"],
        (Some(a), Some(b)) => a == b && e["params"] == extra["params"],
        _ => false,
    };
    all.retain(|e| !repeats(e));
    all.push(extra.clone());
    ours["extras"] = Value::Array(all);
    if let Some(all) = ours.as_object_mut() {
        all.remove("panels");
    }
    ours
}

/// Writes a file into a folder the user approved at install: folder grant, file name, bytes.
pub type Write<'a> = &'a mut dyn FnMut(&str, &str, &[u8]) -> Result<(), String>;

/// Saves the cut list in `result` as a CSV or PDF file, a PDF of part labels, or a DXF file per
/// sheet, when its `file` field asks for one, and notes the name (the names for DXF) in the result.
/// Then shortens the reply when its `reply` field asks for it (`cutlist::shorten`).
pub fn save(entry: &str, params: &Value, result: &mut Value, write: Write) -> Result<(), String> {
    let refused = |name: &str, reason: String| {
        format!(
            "could not save {name}: {reason}. Saving needs a folder for cut lists, approved when the plugin is installed: install it again and enter a folder, or clear Save as"
        )
    };
    // the boards' boxes for a PDF's views (`pdf::views`), never part of the reply
    let views = (result.as_object_mut()).and_then(|list| list.remove("_views"));
    if let Some(name) = cutlist::file_name(entry, params)? {
        cutlist::check_export(result, params["format"] == "dxf")?;
        if params["format"] == "dxf" {
            let layouts = result["layouts"].as_array().cloned().unwrap_or_default();
            let names = dxf::files(&name[..name.len() - 4], &layouts);
            let trim = result["trim_mm"].as_f64().unwrap_or(0.0);
            let mut bytes = 0;
            for (layout, name) in layouts.iter().zip(&names) {
                let data = dxf::render(layout, trim);
                write(cutlist::FOLDER, name, data.as_bytes()).map_err(|r| refused(name, r))?;
                bytes += data.len();
            }
            saved(result, json!(names), bytes);
            return cutlist::shorten(entry, params, result);
        }
        let data = match name.to_lowercase().strip_suffix(".pdf") {
            _ if params["format"] == "labels" => pdf::labels::render(result),
            Some(_) => {
                let mut list = result.clone();
                list["_views"] = views.unwrap_or_default();
                pdf::render(&list, &name[..name.len() - 4], params["diagrams"] != "no")
            }
            None => result["csv"]
                .as_str()
                .unwrap_or_default()
                .as_bytes()
                .to_vec(),
        };
        write(cutlist::FOLDER, &name, &data).map_err(|r| refused(&name, r))?;
        saved(result, json!(name), data.len());
    }
    cutlist::shorten(entry, params, result)
}

/// Notes in a saved cut list's reply what was written: the file's name (the names for DXF),
/// the folder grant it went into (the folder itself is the user's, named by the app's
/// `plugin.grants`) and its size in bytes (all the files' for DXF), so that a script or an agent
/// can tell the file is there.
fn saved(result: &mut Value, names: Value, bytes: usize) {
    result["saved"] = names;
    result["saved_folder"] = json!(cutlist::FOLDER);
    result["saved_bytes"] = json!(bytes);
}

/// Unix seconds, or 0 without the manifest's clock permission (and in unit tests).
fn now() -> u64 {
    #[cfg(target_arch = "wasm32")]
    return guest::craft::plugin::clock::now();
    #[cfg(not(target_arch = "wasm32"))]
    0
}

/// Every body's name, from `inspect.measure`'s `names_only`: nothing is measured. A whole
/// kitchen's full measure takes over a second, this a few ms. What `select` finds by name
/// (`owner`, `parts`, `piece`) reads it as it is.
fn body_names(run: Run) -> Result<Value, String> {
    run("inspect.measure", json!({"names_only": true}))
}

/// `names` (`body_names`) with the bodies of `cabinets` measured (boxes, materials, volumes),
/// the others by name only: what placing, Edit, a panel, a worktop and Apply settings read.
fn measured(names: Value, cabinets: &[String], run: Run) -> Result<Value, String> {
    // each body once: the app refuses a name given twice
    let mut wanted: Vec<String> = Vec::new();
    for body in cabinets.iter().flat_map(|c| select::parts(&names, c)) {
        if !wanted.contains(&body) {
            wanted.push(body);
        }
    }
    if wanted.is_empty() {
        return Ok(names);
    }
    let mut measure = run("inspect.measure", json!({"bodies": wanted}))?;
    let done: Vec<Value> = (measure["bodies"].as_array().into_iter().flatten())
        .map(|b| b["name"].clone())
        .collect();
    let rest = (names["bodies"].as_array().into_iter().flatten())
        .filter(|b| !done.contains(&b["name"]))
        .cloned();
    let rest: Vec<Value> = rest.collect();
    match measure["bodies"].as_array_mut() {
        Some(bodies) => bodies.extend(rest),
        None => measure["bodies"] = json!(rest),
    }
    Ok(measure)
}

/// `measured` for the cabinets of the `picked` bodies.
fn picked_measure(picked: &[String], run: Run) -> Result<Value, String> {
    let names = body_names(run)?;
    let mut owners: Vec<String> = Vec::new();
    for body in picked {
        if let Some(owner) = select::owner(&names, body).map(String::from) {
            if !owners.contains(&owner) {
                owners.push(owner);
            }
        }
    }
    measured(names, &owners, run)
}

pub fn execute(entry: &str, params: &Value, run: Run) -> Result<Value, String> {
    // The hardware models are not boards nor part of a footprint: no function sees them.
    let mut run = |command: &str, args: Value| {
        let mut reply = run(command, args)?;
        if command == "inspect.measure" {
            hardware::hide(&mut reply);
        }
        Ok(reply)
    };
    let run: Run = &mut run;
    // Cabinet's Mode Edit picked is Edit (one dialog for a new cabinet and a change to one);
    // Auto goes by what is picked (`select::auto`, as the dialog hook does).
    let mut params = params.clone();
    let mut entry = match entry == "cabinet" && params["mode"] == "edit" {
        true => "edit",
        false => entry,
    };
    if entry == "cabinet" && params["mode"] == "auto" {
        let design = run(
            "document.inspect",
            json!({"bodies": false, "timeline": false}),
        )?;
        let measure = run("inspect.measure", json!({}))?;
        let picked = select::picked(&params, &design);
        match select::auto(&measure, &picked) {
            select::Auto::Edit(..) => entry = "edit",
            _ => {
                // the Edit fields the dialog hid but sent: a new cabinet takes the settings'
                if let Some(all) = params.as_object_mut() {
                    for key in edit::EDIT_ONLY {
                        all.remove(key);
                    }
                }
            }
        }
    }
    // Drawers (#393): an Edit of the picked drawer's cabinet, its change to the stack only.
    if entry == "drawers" {
        let design = run(
            "document.inspect",
            json!({"bodies": false, "timeline": false}),
        )?;
        let pick = select::picked(&params, &design).into_iter().next();
        let pick = pick.ok_or("pick a drawer, or a board of a cabinet to add a drawer on top")?;
        let change = json!({"action": params["action"], "front": params["front"],
            "kind": params["kind"], "pick": pick});
        params = json!({"selection": [{"type": "body", "name": pick}], "place": "auto",
            edit::DRAWER: change});
        entry = "edit";
    }
    let params = &params;
    // Woodwork settings: the design-wide joinery and hardware of a new cabinet, and the camera.
    let ends = matches!(entry, "cabinet" | "corner" | "edit" | "worktop");
    let stored = match ends || entry == "cutlist" {
        true => run("storage.get", json!({}))?,
        false => Value::Null,
    };
    let summary = entries(entry, params, &stored, run)?;
    // A run that added or rebuilt a cabinet frames the model in the window (0.45; the
    // preview's dry runs leave the camera alone). Fit frames the selection when there is one,
    // such as the board a cabinet was placed against, so that is cleared first. Woodwork
    // settings' Camera `leave` leaves the view as it is; the selection is still cleared, so the
    // next run does not place against a board picked before this one.
    if ends {
        run("select.clear", json!({}))?;
        if settings::fits(&stored) {
            run("view.fit", json!({}))?;
        }
    }
    Ok(summary)
}

/// mm per unit of the dialog's `units`.
fn unit_mm(params: &Value) -> f64 {
    if params["units"] == "in" {
        25.4
    } else {
        1.0
    }
}

/// Keeps where a picked edge (`field`'s first) is on its body (`line::relative`) and its index
/// now, so the next read finds it also after its cabinet was built again, made bigger or moved.
fn remember_place(params: &mut Value, field: &str, edges: &Value, index: u64) {
    if let Some(place) = line::relative(edges, index) {
        params[field][0]["box"] = place;
        if params[field][0]["type"] == "edge" {
            params[field][0]["index"] = json!(index);
        }
    }
}

/// Place: Along a line (#147). Reads the picked sketch line, edge or wall face (`line`), and
/// with Width from line sets the width, with a Height from line pick (`height_line`) the height, with a Depth from line pick
/// (`depth_line`) the depth:
/// over a sketch line's driving length dimension when it has one (named first if the app named
/// it `d<n>`), so the cabinet follows it with no rebuild; else read now, and again by Apply
/// settings. Returns the line, the way the front faces, and what the summary says about it.
fn along_line(
    params: &mut Value,
    design: &Value,
    run: Run,
) -> Result<(line::Line, [f64; 2], String), String> {
    let picked = params["line"][0].clone();
    let tall = params["height_line"][0].clone();
    let deep = params["depth_line"][0].clone();
    // A command that fails ends the whole run, so a pick that is gone (Apply settings reads
    // a remembered one) is refused here, where the caller can leave the cabinet standing.
    let bodies = match [&picked, &tall, &deep]
        .iter()
        .any(|p| p["body"].is_string())
    {
        true => body_names(run)?,
        false => Value::Null,
    };
    for pick in [&picked, &tall, &deep].into_iter().filter(|p| !p.is_null()) {
        there(pick, design, &bodies)?;
    }
    let (line, sketch) = match picked["type"].as_str() {
        Some("external_sketch_curve") => {
            let sketch = run("sketch.inspect", json!({"sketch": picked["sketch"]}))?;
            let curve = picked["id"].as_str().unwrap_or_default();
            let found = line::from_sketch(&sketch, curve)?;
            (found, Some((sketch, curve.to_string())))
        }
        Some(kind @ ("edge" | "face")) => {
            let body = json!({"body": picked["body"]});
            let edges = run("model.edges", body.clone())?;
            let faces = run("model.faces", body)?;
            // a face: its bottom edge, found again as an edge once placed
            let index = match kind == "edge" || picked["box"].is_object() {
                true => line::edge_index(&edges, &picked, true),
                false => {
                    let face = picked["index"].as_u64().unwrap_or(u64::MAX);
                    line::face_bottom(&edges, &faces, face)?
                }
            };
            let found = line::from_edge(&edges, &faces, index)?;
            remember_place(params, "line", &edges, index);
            (found, None)
        }
        _ => {
            return Err(
                "Along a line: pick a line (a sketch line, a model edge or a wall face)".into(),
            )
        }
    };
    let front = line::facing(&line, params["faces"] == "flip");
    let start = params["start_at"].as_str().unwrap_or("left").to_string();
    check(
        matches!(start.as_str(), "left" | "right" | "middle"),
        "start_at must be left, right or middle",
    )?;
    let scale = unit_mm(params);
    let unit = if scale == 1.0 { "mm" } else { "in" };
    let offset = num(params, "offset", 0.0)?;
    let mut said = Vec::new();
    if params["width_from_line"] == true {
        // Drawer sizing works the width out from the boxes' inside: one or the other.
        check(
            params["sizing"] != "drawer",
            "Width from line and Size by the drawers' inside don't go together: pick one",
        )?;
        let width = line::width(&line, &start, offset * scale);
        check(width > 0.0, "the line is shorter than the offset")?;
        params["width"] = json!((width / scale * 1e6).round() / 1e6);
        params["sizing"] = json!("outside");
        match follow(line.dimension.clone(), sketch, design, run)? {
            Some(name) => {
                let off = if start == "middle" {
                    2.0 * offset.abs()
                } else {
                    offset
                };
                params["_line"]["width"] = json!(match off == 0.0 {
                    true => name.clone(),
                    false => format!("{name} - {off} {unit}"),
                });
                said.push(format!("width follows {name}"));
            }
            None => said.push("width read from the line".to_string()),
        }
    }
    // Height from line and Depth from line: a second and third pick, any direction, its length
    // the size, over a sketch line's driving dimension.
    for (key, what, pick) in [("height", "Height", &tall), ("depth", "Depth", &deep)] {
        if pick.is_null() {
            continue;
        }
        let (length, dimension, sketch) = match pick["type"].as_str() {
            Some("external_sketch_curve") => {
                let sketch = run("sketch.inspect", json!({"sketch": pick["sketch"]}))?;
                let curve = pick["id"].as_str().unwrap_or_default().to_string();
                let (length, dimension) = line::sketch_length(&sketch, &curve)?;
                (length, dimension, Some((sketch, curve)))
            }
            Some("edge") => {
                let edges = run("model.edges", json!({"body": pick["body"]}))?;
                let index = line::edge_index(&edges, pick, false);
                let length = line::edge_length(&edges, index)?;
                remember_place(params, &format!("{key}_line"), &edges, index);
                (length, None, None)
            }
            _ => return Err(format!("{what} from line: pick a sketch line or an edge")),
        };
        if key == "depth" {
            // Drawer sizing works the depth out from the boxes' inside: one or the other.
            check(
                params["sizing"] != "drawer",
                "Depth from line and Size by the drawers' inside don't go together: pick one",
            )?;
            params["sizing"] = json!("outside");
        }
        // on a base that keeps the overall height, the line is floor to top (#293)
        let lift = match key {
            "height" => params["base_lift"].as_f64().unwrap_or(0.0),
            _ => 0.0,
        };
        let value = ((length - lift) / scale * 1e6).round() / 1e6;
        params[key] = json!(value);
        match follow(dimension, sketch, design, run)? {
            Some(name) => {
                params["_line"][key] = json!(match lift > 0.0 {
                    true => format!("{name} - {lift} mm"),
                    false => name.clone(),
                });
                said.push(format!("{key} follows {name}"));
            }
            None => {
                // A line with no driving dimension (an edge, or a sketch line nobody
                // dimensioned): the size follows no parameter, so it is the number the line
                // is read at (#332). The run's expression must not take its place: the size
                // would stop following the line.
                params["_line"][key] = json!(format!("{value} {unit}"));
                said.push(format!("{key} read from the line"));
            }
        }
    }
    let mut message = String::from("Placed along the line");
    if !said.is_empty() {
        message += &format!(", {}", said.join(", "));
    }
    message += ". Apply settings reads the line again after it changes";
    Ok((line, front, message))
}

/// Whether a picked line's sketch (`document.inspect`'s `sketches`) or body (`body_names`) is
/// still in the design.
fn there(pick: &Value, design: &Value, bodies: &Value) -> Result<(), String> {
    let found = match (pick["sketch"].as_u64(), pick["body"].as_str()) {
        (Some(id), _) => (design["sketches"].as_array().into_iter().flatten())
            .any(|s| s["id"].as_u64() == Some(id)),
        (None, Some(body)) => {
            (bodies["bodies"].as_array().into_iter().flatten()).any(|b| b["name"] == body)
        }
        (None, None) => true, // what it is, `along_line` says
    };
    check(found, "the picked line is no longer in the design")
}

/// A sketch line's driving dimension as the parameter to follow: named after the sketch and
/// the line first when the app named it (`d1`). None without one.
fn follow(
    dimension: Option<String>,
    sketch: Option<(Value, String)>,
    design: &Value,
    run: Run,
) -> Result<Option<String>, String> {
    let (Some(dimension), Some((sketch, curve))) = (dimension, sketch) else {
        return Ok(None);
    };
    if !line::unnamed(&dimension) {
        return Ok(Some(dimension));
    }
    let sketch_name = sketch["name"].as_str().unwrap_or("Line");
    let name = line::dimension_name(sketch_name, &curve, design);
    let rename = json!({"name": dimension, "new_name": name});
    run("parameters.rename", rename)?;
    Ok(Some(name))
}

/// Whether an Edit gave a size another value, and not just the dialog's rounding of the one it
/// showed (three decimals, so 15.748 for 15.748031 in): a size from a line is only detached by
/// the first.
fn overridden(params: &Value, base: &Value, key: &str) -> bool {
    match (params[key].as_f64(), base[key].as_f64()) {
        (Some(a), Some(b)) => (a - b).abs() > 0.0006,
        _ => true,
    }
}

/// Depth from line sizes the depth, Size by the drawers' inside works it out: one or the other
/// (`along_line` says so for a new cabinet; Edit checks before it deletes the cabinet).
fn depth_line_or_drawers(params: &Value) -> Result<(), String> {
    let line = params["depth_line"]
        .as_array()
        .is_some_and(|l| !l.is_empty());
    check(
        !(line && params["sizing"] == "drawer"),
        "Depth from line and Size by the drawers' inside don't go together: pick one",
    )
}

/// Place Along a line's fields, which only a cabinet placed so keeps.
const LINE_FIELDS: [&str; 7] = [
    "line",
    "height_line",
    "depth_line",
    "start_at",
    "offset",
    "faces",
    "width_from_line",
];

/// Whether a cabinet's params place it along a line it remembers.
fn along(params: &Value) -> bool {
    params["line"].as_array().is_some_and(|l| !l.is_empty())
}

/// Grounds a cabinet made on the origin and moves it along its line: turned to face the
/// front, its translation expressions over its own width and depth (`Kit`'s `centre`), so it
/// grows away from its Start at end. A grounded occurrence keeps following them only when it
/// was grounded before the move (grounded after, it stays where it was).
fn place_along(
    occurrence: &Value,
    summary: &mut Value,
    params: &Value,
    found: &(line::Line, [f64; 2], String),
    run: Run,
) -> Result<(), String> {
    let (line, front, message) = found;
    let start = params["start_at"].as_str().unwrap_or("left");
    let offset = num(params, "offset", 0.0)? * unit_mm(params);
    let centre = &summary["centre"];
    let size = [0, 1].map(|i| centre[i].as_str().unwrap_or("0 mm").to_string());
    let (at, degrees) = line::translate(line, *front, start, offset, [&size[0], &size[1]]);
    run(
        "occurrence.ground",
        json!({"occurrence": occurrence, "grounded": true}),
    )?;
    if degrees != 0 {
        run(
            "occurrence.move",
            json!({"occurrence": occurrence, "axis": [0, 0, 1],
                "angle": format!("{degrees} deg"), "move_grounded": true}),
        )?;
    }
    run(
        "occurrence.move",
        json!({"occurrence": occurrence, "space": "world", "translate": at, "move_grounded": true}),
    )?;
    summary["placed"] = json!("along the line");
    summary["line"] = json!(message);
    Ok(())
}

fn entries(entry: &str, params: &Value, stored: &Value, run: Run) -> Result<Value, String> {
    // One Cabinet dialog for both builders: a corner shape goes to the corner one, with the
    // fields it knows (its `doors` are the dialog's `corner_doors`), and is remembered as such.
    let corner;
    let (entry, params) = match params["shape"].as_str() {
        Some("L-shaped" | "diagonal") if entry == "cabinet" => {
            let mut p = params.clone();
            if let Some(all) = p.as_object_mut() {
                if let Some(doors) = all.remove("corner_doors") {
                    all.insert("doors".into(), doors);
                }
            }
            corner = p;
            ("corner", &corner)
        }
        _ => (entry, params),
    };
    match entry {
        "cabinet" | "corner" => {
            // Where it goes: on the origin, or against the cabinet that is selected.
            let mut place = params["place"].as_str().unwrap_or("origin");
            check(
                matches!(
                    place,
                    "origin" | "auto" | "right" | "left" | "above" | "line"
                ),
                "place must be origin, auto, right, left, above or line",
            )?;
            let matching = match params["match"].as_str().unwrap_or("no") {
                "no" => false,
                "selected" => true,
                _ => return Err("match must be no or selected".into()),
            };
            let mut params = params.clone();
            settings::design(entry, &mut params, stored);
            // The settings' defaults for its per-cabinet fields now, which it remembers: Apply
            // settings later changes only those it still has (`settings::apply`).
            params["_defaults"] = settings::defaults(entry, &params["units"], stored);
            let design = run(
                "document.inspect",
                json!({"bodies": false, "timeline": false}),
            )?;
            let picked = select::picked(&params, &design);
            // Match selected with nothing picked or selected: the dialog hides the field then,
            // but still sends a value it had.
            let matching = matching && !picked.is_empty();
            let measure = match matching || !matches!(place, "origin" | "line") {
                true => picked_measure(&picked, run)?,
                false => Value::Null,
            };
            if place == "auto" {
                // By the board that is selected: its side, or its top.
                place = select::side(&picked, &measure);
                params["place"] = json!(place);
            }
            if entry == "corner" {
                // Settled here, so the cabinet remembers which it became: Edit builds it
                // again without knowing where it was placed.
                params["corner"] = json!(corner::hand(&params)?);
            }
            let (mut beside, mut beyond) = (None, false);
            // A name that is taken gets the next free number: Cabinet, Cabinet 2, Cabinet 3.
            let name = params["name"].as_str().unwrap_or("Cabinet");
            params["name"] = json!(kit::free_name(name, &design));
            // Against the selected cabinet: Auto settled above.
            let beside_one = !matches!(place, "origin" | "line");
            // Not along a line: no line fields, or Apply settings would place it along one.
            if place != "line" {
                if let Some(all) = params.as_object_mut() {
                    for key in LINE_FIELDS {
                        all.remove(key);
                    }
                }
            }
            // Along a line: read it now, as Width from line sizes the cabinet.
            let along = match place {
                "line" => Some(along_line(&mut params, &design, run)?),
                _ => None,
            };
            if matching || beside_one {
                let mut found = select::cabinet(&picked, &measure)?;
                if matching {
                    params["_match"] = kit::matched(&found.name, &design)?;
                    // a match after a base: the new cabinet takes the lift off too (#347)
                    if let Some(lift) = params["_match"]["lift"].as_f64().filter(|l| *l > 0.0) {
                        params["base_lift"] = json!(lift);
                    }
                    // the run's shared parameters, made and pointed at the first time
                    let setup = params["_match"]["setup"].take();
                    for step in setup.as_array().into_iter().flatten() {
                        run(step[0].as_str().unwrap_or_default(), step[1].clone())?;
                    }
                }
                // A panel on that side: the new cabinet stands beyond it, not linked, since the
                // link holds the two sides' seats together.
                beyond = matches!(place, "left" | "right") && found.with_panel(&measure, place);
                if beside_one {
                    beside = Some(found);
                }
            }
            if entry == "cabinet" {
                cabinet::from_drawers(&mut params)?;
            }
            let (mut summary, made) = make(entry, &params, &design, run)?;
            let mut held = false;
            if let Some(found) = &along {
                place_along(&made["occurrence"], &mut summary, &params, found, run)?;
                held = true; // grounded before the move, so it follows its sizes
            }
            if let Some(other) = beside {
                // Against that cabinet's side, or on top of it, turned the way it is turned.
                let size = |key: &str| summary["size"][key].as_f64().unwrap_or(0.0);
                let (at, degrees) = other.seat(place, size("width"), size("depth"));
                // plain numbers: this command takes mm whatever the design's unit is
                let mut to =
                    json!({"occurrence": made["occurrence"], "space": "world", "translate": at});
                if degrees != 0 {
                    to["axis"] = json!([0, 0, 1]);
                    to["angle"] = json!(format!("{degrees} deg"));
                }
                run("occurrence.move", to)?;
                summary["placed"] = json!(format!("{place} of {}", other.name));
                let name = summary["name"].as_str().unwrap_or_default().to_string();
                held = !beyond && link(&other, place, &name, at, run)?;
                summary["linked"] = json!(held);
            }
            // Grounded, so that its doors and drawers have something fixed to open against,
            // unless it is held to the cabinet it stands against, which is. To move the
            // cabinet later, unground it first, or delete its link.
            if !held {
                run(
                    "occurrence.ground",
                    json!({"occurrence": made["occurrence"], "grounded": true}),
                )?;
            }
            Ok(summary)
        }
        "edit" => {
            // The picked cabinet, built again where it stands with the dialog's fields, which
            // start as it is: left so, nothing is built. Its parameters stay, so what is linked
            // to it still follows.
            let rebuild_anyway = params["rebuild_anyway"] == true;
            let design = run(
                "document.inspect",
                json!({"bodies": false, "timeline": false}),
            )?;
            let picked = select::picked(params, &design);
            let measure = picked_measure(&picked, run)?;
            let mut names: Vec<String> = Vec::new();
            for body in &picked {
                if let Some(owner) = select::owner(&measure, body).map(String::from) {
                    if !names.contains(&owner) {
                        names.push(owner);
                    }
                }
            }
            let name = match names.as_slice() {
                [] => select::piece(&picked, &measure)?, // says why
                [one] => one.clone(),
                _ => return Err("Edit changes one cabinet: pick a board of only one".into()),
            };
            let about = run("component.metadata", json!({"component": name}))?;
            let ours = &about["metadata"][edit::KEY];
            let entry = ours["entry"].as_str().unwrap_or_default();
            // A cabinet made before Edit's file: the dialog could not show its values, so a
            // field still at the dialog's default is taken as unchanged (`edit::unshown`), and
            // the file is written now, for the next time.
            let file = run("_get_blob", json!({"name": edit::blob(&name)}));
            let unshown = file.as_ref().map_or(true, Value::is_null);
            edit::design_wide(entry, params).map_err(|e| format!("`{name}`: {e}"))?;
            let mut changes = edit::taken(entry, params);
            if unshown {
                changes = edit::unshown(&changes);
                let (_, now) = edit::merge(ours, &json!({}), &design)?;
                let parts = select::parts(&measure, &name);
                let copy = edit::copy(entry, &now, &name, parts.iter().map(|b| b.as_str()));
                let file = json!({"name": edit::blob(&name), "data": copy});
                run("_put_blob", file)?;
            }
            // Place in Edit: Auto keeps it, Along a line sets (or changes) its line, At the
            // origin takes it off its line (where it stands).
            let place = params["place"].as_str().unwrap_or("auto");
            check(
                matches!(place, "auto" | "line" | "origin"),
                "place: in Edit, Auto keeps the cabinet where it is, Along a line puts it on a line, At the origin takes it off its line",
            )?;
            if place == "line" {
                for key in LINE_FIELDS.iter().filter(|k| !params[**k].is_null()) {
                    changes[key] = params[*key].clone();
                }
                // a pick sent back as it was shown is the remembered one (with its place on its body)
                for key in ["line", "height_line", "depth_line"] {
                    if edit::same_pick(&params[key], &ours["params"][key]) {
                        changes[key] = ours["params"][key].clone();
                    }
                }
            }
            let changes = settings::edit_plinth(&changes, ours, &design, stored);
            let (entry, mut params) =
                edit::merge(ours, &changes, &design).map_err(|e| format!("`{name}`: {e}"))?;
            match place {
                "origin" => {
                    if let Some(all) = params.as_object_mut() {
                        LINE_FIELDS.iter().for_each(|k| drop(all.remove(*k)));
                    }
                }
                "line" => check(
                    along(&params),
                    "line: Place Along a line needs a Line: pick a sketch line, an edge or a wall face",
                )?,
                _ => {}
            }
            // The dialog shows the cabinet as it is: left as shown, nothing to build.
            let (_, base) = edit::merge(ours, &json!({}), &design)?;
            let before = base.clone();
            let changed = edit::changed(&params, &base);
            if changed.is_empty() {
                let message = format!("{name}: nothing changed");
                return Ok(json!({"name": name, "edited": false, "message": message}));
            }
            // A width or height typed in Edit is the cabinet's own from now on, not the line's.
            let typed =
                |key: &str| changed.iter().any(|c| c == key) && overridden(&params, &base, key);
            let [width, height, depth] = ["width", "height", "depth"].map(typed);
            if width {
                params["width_from_line"] = json!(false);
            }
            if height {
                params["height_line"] = json!([]);
            }
            if depth {
                params["depth_line"] = json!([]);
            }
            // before the component is deleted: a depth line and drawer sizing cannot go together
            depth_line_or_drawers(&params)?;
            let tree = run("component.list", json!({}))?;
            let base = reached_base(&about, &tree, run);
            // off the base it was lowered for (#303): its own height back. Before the check
            // below, which builds the cabinet it is given: a draft height would refuse a
            // replacement the rebuild itself accepts (#297).
            if base.is_none() {
                base::fitted(&mut params, 0.0, false);
            }
            // The sizes the rebuild settles, taken before the check so both build one cabinet
            // (#297): its drawers' outside, and the line it stands on read again.
            let (mut params, found) = settle(&entry, &params, &design, run)?;
            // What building it again would throw away: the features and bodies in it that
            // Woodwork did not make. Refused unless Rebuild anyway is ticked, naming them so
            // they can be moved out first, and before anything is changed.
            let timeline = run(
                "document.inspect",
                json!({"bodies": false, "timeline": "summary"}),
            )?;
            let losses = lost(&name, &entry, &params, &timeline, run)?;
            if anything_lost(&losses) && !rebuild_anyway {
                return Err(format!(
                    "`{name}` would lose what Woodwork did not make: {}. Tick Rebuild anyway to build it again without them, or move them out of the cabinet first.",
                    lost_parts(&losses)
                ));
            }
            // A size that followed a line and no longer does (the line off, or Width from line
            // unticked, a Height or Depth line cleared) keeps its value as a plain number.
            let prefix = kit::prefix(&name);
            let following = |on: &Value, key: &str| match key {
                "width" => on["width_from_line"] == true,
                _ => on[format!("{key}_line")][0].is_object(),
            };
            for key in ["width", "height", "depth"] {
                if following(&before, key) && !following(&params, key) {
                    if let Some(mm) = params["_existing"][key].as_f64() {
                        let args = json!({"name": format!("{prefix}_{key}"), "expression": format!("{mm} mm")});
                        run("parameters.change", args)?;
                    }
                }
            }
            // A size put on a line (or on another one) of the length it has now: its parameter
            // would keep its old expression, as only a changed value is written; so it is told
            // it differs (`_existing`), and gets the line's expression.
            let line_of = |on: &Value, key: &str| match key {
                "width" => on["line"].clone(),
                _ => on[format!("{key}_line")].clone(),
            };
            for key in ["width", "height", "depth"] {
                let moved = !following(&before, key)
                    || !edit::same_pick(&line_of(&params, key), &line_of(&before, key));
                if following(&params, key) && moved {
                    if let Some(mm) = params["_existing"][key].as_f64() {
                        params["_existing"][key] = json!(mm + 1.0);
                    }
                }
            }
            // put on a line, it is no longer held beside another cabinet (a base still holds it)
            let mut about = about;
            let link = &mut about["metadata"][edit::KEY]["link"];
            let moved = changed.iter().any(|c| LINE_FIELDS.contains(&c.as_str()));
            if place == "line" && moved && link["place"] != "base" {
                *link = Value::Null;
            }
            let mut summary = rebuild(
                &name,
                &about,
                &entry,
                &params,
                Some(found),
                &design,
                &measure,
                false,
                run,
            )?;
            if anything_lost(&losses) {
                summary["lost"] = json!({});
                summary["lost"][name.as_str()] = losses.clone();
                summary["message"] = json!(format!(
                    "{name} built again, lost {}",
                    lost_message(std::slice::from_ref(&losses))
                ));
            }
            summary["edited"] = json!(true);
            // A new size on a base: the frame is numeric, so it is made again by a run of
            // its own (#198), which an Edit has no room for in its 256 commands.
            if let Some(base) = base.filter(|_| base::resized(&changed)) {
                summary["base"] = json!(format!(
                    "{base} still has its old frame: run Base {base} again, or Apply settings, to fit it"
                ));
            }
            summary["changed"] = json!(changed);
            Ok(summary)
        }
        "material" => {
            // A board material for the selected cabinet, or for just the selected parts.
            let design = run(
                "document.inspect",
                json!({"bodies": false, "timeline": false}),
            )?;
            let picked = select::picked(params, &design);
            let board = params["material"].as_str().unwrap_or("Birch plywood");
            let bodies = match params["scope"].as_str().unwrap_or("cabinet") {
                "parts" => picked,
                // All of it: a worktop (a torsion box's too) or a base, which also remember
                // it for the next time they are made (#397), or a cabinet
                "cabinet" => match picked.first() {
                    Some(first) => whole(first, board, run)?,
                    None => Vec::new(),
                },
                _ => return Err("scope must be cabinet or parts".into()),
            };
            // a glass door's pane stays glass
            let bodies: Vec<String> = bodies
                .into_iter()
                .filter(|b| !fittings::is_glass(b))
                .collect();
            if bodies.is_empty() {
                return Err(
                    "select a cabinet, worktop or base, or some of its parts, first".into(),
                );
            }
            material::assign(run, board, &bodies)?;
            Ok(json!({"material": board, "bodies": bodies}))
        }
        "panel" => {
            // An end panel or a filler on one end of the selected cabinet, inside
            // its component.
            let design = run(
                "document.inspect",
                json!({"bodies": false, "timeline": false}),
            )?;
            let picked = select::picked(params, &design);
            let measure = picked_measure(&picked, run)?;
            let name = select::cabinet(&picked, &measure)?.name;
            let board = picked[0].get(name.len() + 1..).unwrap_or_default();
            let side = panel::side(params, board)?;
            // Not where another cabinet stands: the one this was placed against, or one
            // placed against this. Their link notes say which side; this one's own only while
            // its link is still there (the note stays when the joint goes).
            let about = run("component.metadata", json!({"component": name}))?;
            let tree = run("component.list", json!({}))?;
            let joints = run("joint.list", json!({}))?;
            let held = edit::links(&tree, &joints, &name).iter().any(|l| l.1);
            let place = about["metadata"][edit::KEY]["link"]["place"].as_str();
            let mut taken = vec![match place.filter(|_| held) {
                Some("right") => "left",
                Some("left") => "right",
                _ => "",
            }];
            for other in edit::hanging(&tree, &joints, &name) {
                let about = run("component.metadata", json!({"component": other}))?;
                let place = about["metadata"][edit::KEY]["link"]["place"].as_str();
                taken.push(match place {
                    Some("right") => "right",
                    Some("left") => "left",
                    _ => "",
                });
            }
            check(
                !taken.contains(&side),
                &format!(
                    "`{name}` has a cabinet against its {side}: a panel there would stand in it"
                ),
            )?;
            let mut params = params.clone();
            params["side"] = json!(side);
            let bodies = panel(&name, &params, &measure, run)?;
            Ok(json!({"cabinet": name, "side": side, "bodies": bodies}))
        }
        "bolts" => {
            // Connector bolts (#260) through the touching sides of the picked cabinets, as
            // Base drills them, without a base.
            let design = run(
                "document.inspect",
                json!({"bodies": false, "timeline": false}),
            )?;
            let names = body_names(run)?;
            let mut cabinets: Vec<String> = Vec::new();
            for body in select::picked(params, &design) {
                let cabinet = select::owner(&names, &body)
                    .ok_or(format!("`{body}` is not part of a cabinet"))?;
                if !cabinets.iter().any(|c| c == cabinet) {
                    cabinets.push(cabinet.to_string());
                }
            }
            check(
                cabinets.len() > 1,
                "pick a board of each cabinet to bolt together: two or more, side by side",
            )?;
            let now = measured(names, &cabinets, run)?;
            let holes = base::bolts(&now, &cabinets)?;
            check(
                !holes.is_empty(),
                "no two of the picked cabinets stand side to side, touching",
            )?;
            cut_world(
                &now,
                &bolt_cuts(&holes),
                &timeline_names(run)?,
                Vec::new(),
                run,
            )?;
            // Remembered on every cabinet of the run, so Edit and Apply settings drill them
            // again: the cabinets it bolted in name order, one entry for that set.
            let mut sorted = cabinets.clone();
            sorted.sort();
            let extra = json!({"entry": "bolts", "params": {"cabinets": sorted}});
            for cabinet in &cabinets {
                let about = run("component.metadata", json!({"component": cabinet}))?;
                let ours = &about["metadata"][edit::KEY];
                if !ours.is_object() {
                    continue;
                }
                let ours = with_extra(ours, &extra);
                run(
                    "component.metadata.set",
                    json!({"component": cabinet, "values": { edit::KEY: ours }}),
                )?;
            }
            Ok(json!({"bolts": holes.len(), "cabinets": cabinets}))
        }
        "base" => {
            // A base (#101) under the picked cabinets: a frame on casters in a component
            // of its own, at world coordinates like a worktop, and the cabinets stood on it.
            // Run again with its name, it is made again (over the cabinets it remembers when
            // none is picked), and the cabinets go up or down to its new top.
            let design = run(
                "document.inspect",
                json!({"bodies": false, "timeline": false}),
            )?;
            let names = body_names(run)?;
            let tree = run("component.list", json!({}))?;
            let components: Vec<&str> = (tree["components"].as_array().into_iter().flatten())
                .filter_map(|c| c["name"].as_str())
                .collect();
            let mut params = params.clone();
            let name = params["name"].as_str().unwrap_or("Base").trim().to_string();
            let mut cabinets: Vec<String> = Vec::new();
            // A board of this base picked (#239): the cabinets picked beside it are added to the
            // ones it stands under, not put in their place.
            let ours = base::file(&name);
            let mut adding = false;
            for body in select::picked(&params, &design) {
                if base::owner(&body, &[ours.as_str()]).is_some() {
                    adding = true;
                    continue;
                }
                let cabinet = select::owner(&names, &body)
                    .ok_or(format!("`{body}` is not part of a cabinet"))?;
                if !cabinets.iter().any(|c| c == cabinet) {
                    cabinets.push(cabinet.to_string());
                }
            }
            let again = components.contains(&name.as_str());
            // Its parameters (the frame joints', #292) are named after its prefix: one that is
            // another component's (`Cart 1` and `Cart-1`) would take over that one's.
            let prefix = kit::prefix(&name);
            if let Some(other) =
                (components.iter()).find(|c| **c != name && kit::prefix(c) == prefix)
            {
                return Err(format!(
                    "name: `{name}` would share its parameters with `{other}`; choose another"
                ));
            }
            if again {
                let about = run("component.metadata", json!({"component": name}))?;
                let ours = &about["metadata"][edit::KEY];
                check(
                    ours["entry"] == "base",
                    &format!("name: `{name}` is taken; choose another"),
                )?;
                if cabinets.is_empty() || adding {
                    let all = ours["cabinets"].as_array().into_iter().flatten();
                    let kept: Vec<String> =
                        all.filter_map(|c| c.as_str().map(String::from)).collect();
                    let new = cabinets.into_iter().filter(|c| !kept.contains(c));
                    cabinets = kept.iter().cloned().chain(new).collect();
                }
            }
            let measure = measured(names, &cabinets, run)?;
            // a cabinet deleted since the base remembered it is left out
            cabinets.retain(|c| select::named(&measure, c).is_ok());
            // On the frame, not on a plinth (#281): a cabinet made with one (board, notch, legs
            // or casters) is built again with Plinth No first, as Edit would, so its bottom
            // rests on the frame and gets the screws. Remembered, so Apply settings keeps it so.
            // Keep height (#303) builds it again lower by the base's lift, in the same rebuild.
            let (lift, keep) = (base::lift(&params)?, base::keeps_height(&params));
            // The worktops over these cabinets (#303): kept at their height, a cabinet under one
            // is lower by its thickness too, and the worktop is made again on the new tops.
            // (made again also without keeping the height: the cabinets under them move)
            let mut worktops: Vec<(String, Value, Vec<String>)> = Vec::new();
            {
                let tree = run("component.list", json!({}))?;
                for c in tree["components"].as_array().into_iter().flatten() {
                    let Some(other) = c["name"]
                        .as_str()
                        .filter(|n| !cabinets.iter().any(|c| c == n))
                    else {
                        continue;
                    };
                    let about = run("component.metadata", json!({"component": other}))?;
                    let ours = &about["metadata"][edit::KEY];
                    if ours["entry"] == "worktop" {
                        let all = ours["cabinets"].as_array().into_iter().flatten();
                        let under = all.filter_map(|c| c.as_str().map(String::from)).collect();
                        worktops.push((other.to_string(), ours["params"].clone(), under));
                    }
                }
            }
            // A cabinet made by a newer Woodwork is refused before any of them is built again
            // (#298): the refusal is known from its metadata, so a run that stopped after the
            // first cabinets would leave the design part-changed for nothing.
            for cabinet in &cabinets {
                let about = run("component.metadata", json!({"component": cabinet}))?;
                let ours = &about["metadata"][edit::KEY];
                if ours["entry"]
                    .as_str()
                    .is_some_and(|e| matches!(e, "cabinet" | "corner"))
                {
                    edit::refuse_newer(ours)?;
                }
            }
            // The cabinets the base rebuilds (#281: to drop a plinth, #303: to fit their
            // height): those on it with a plinth or a height to fit, with the values the
            // rebuild builds them with.
            let design = run(
                "document.inspect",
                json!({"bodies": false, "timeline": false}),
            )?;
            let mut rebuilds: Vec<(String, String, Value, Value)> = Vec::new();
            for cabinet in &cabinets {
                let about = run("component.metadata", json!({"component": cabinet}))?;
                let ours = &about["metadata"][edit::KEY];
                let Some(entry) = ours["entry"]
                    .as_str()
                    .filter(|e| matches!(*e, "cabinet" | "corner"))
                else {
                    continue;
                };
                let (_, mut plain) = edit::merge(ours, &json!({}), &design)?;
                // and kept at its overall height (#303): lower by the lift
                let top = base::worktop_on(cabinet, &worktops);
                let fitted = base::fitted(&mut plain, lift + top, keep);
                if plain["plinth"].as_f64().unwrap_or(0.0) <= 0.0 && !fitted {
                    continue;
                }
                plain["plinth"] = json!(0);
                rebuilds.push((cabinet.clone(), entry.to_string(), about, plain));
            }
            // #297: what rebuilding each of them would throw away, checked before any of them
            // is deleted: the run stops and names them, unless Rebuild anyway is ticked.
            // ponytail: the base's turn is at the end of the run, so a refusal here leaves the
            // cabinets the run picked already built; the base's own cabinets are not touched.
            let timeline = run(
                "document.inspect",
                json!({"bodies": false, "timeline": "summary"}),
            )?;
            let mut losses: Vec<(String, Value)> = Vec::new();
            for (cabinet, entry, _, plain) in &rebuilds {
                let (ready, _) = settle(entry, plain, &design, run)?;
                let theirs = lost(cabinet, entry, &ready, &timeline, run)?;
                if anything_lost(&theirs) {
                    losses.push((cabinet.clone(), theirs));
                }
            }
            // Rebuild anyway is Apply settings' tick (#297): the run may rebuild the cabinets
            // without what they hold.
            let rebuild_anyway = params["rebuild_anyway"] == true;
            if !losses.is_empty() && !rebuild_anyway {
                let each: Vec<String> = losses
                    .iter()
                    .map(|(name, found)| format!("`{name}`: {}", lost_parts(found)))
                    .collect();
                let what = each.join("; ");
                return Err(match params.get("rebuild_anyway") {
                    // Apply settings: the tick is in the dialog the run came from
                    Some(_) => format!(
                        "Apply settings would lose what Woodwork did not make: {what}. Tick Rebuild anyway to build them again without them, or move them out of the cabinets first."
                    ),
                    // the Base dialog has no tick: Apply settings has one
                    None => format!(
                        "Base would lose what Woodwork did not make: {what}. Move them out of the cabinets first, or run Apply settings with Rebuild anyway."
                    ),
                });
            }
            let mut dropped = false;
            for (cabinet, entry, about, plain) in &rebuilds {
                let design = run(
                    "document.inspect",
                    json!({"bodies": false, "timeline": false}),
                )?;
                rebuild(
                    cabinet, about, entry, plain, None, &design, &measure, false, run,
                )?;
                dropped = true;
            }
            let measure = match dropped {
                true => measured(body_names(run)?, &cabinets, run)?,
                false => measure,
            };
            let (plans, floors) = base::plans(&measure, &cabinets)?;
            params["name"] = json!(name);
            if base::timber(&params)?.is_some() {
                params["material"] = json!(material::TIMBER.0);
            }
            // the toe recess and kick board go by the way the first cabinet faces (#302)
            params["_front"] = json!(base::front(&measure, &cabinets[0]));
            // The frame's joinery sizes and counts (#292) are parameters of the base's: a base made
            // again keeps them (`Kit`'s `_existing`, in mm).
            let design = run(
                "document.inspect",
                json!({"bodies": false, "timeline": false}),
            )?;
            let keys = (joint::SIZES.iter().map(|s| s.0)).chain(joint::COUNTS);
            let existing: Map<String, Value> = keys
                .filter_map(|key| {
                    let id = format!("{prefix}_{key}");
                    let all = design["params"].as_array().into_iter().flatten();
                    let found = all.into_iter().find(|p| p["name"] == id.as_str())?;
                    Some((key.to_string(), found["value"].clone()))
                })
                .collect();
            params["_existing"] = Value::Object(existing);
            let built = base::build(&params, &plans)?;
            let lift = built.1["lift"].as_f64().unwrap_or(0.0);
            if again {
                release(&name, &tree, run)?;
                run("component.delete", json!({"component": name}))?;
            }
            let tree = run("component.list", json!({}))?;
            // ponytail: made in the active component at world coordinates, as a worktop is, so
            // that component must stand on the origin, unturned.
            let (mut summary, made) = component(built, &params, "Birch plywood", run)?;
            // The kick boards in the fronts' material (#302): the first cabinet's door or front,
            // else its sides'.
            let kicks: Vec<String> = (summary["kicks"].as_array().into_iter().flatten())
                .filter_map(|k| Some(format!("{name} {}", k.as_str()?)))
                .collect();
            if let Some(look) = base::kick_material(&measure, &cabinets[0]) {
                if !kicks.is_empty() {
                    run(
                        "material.assign",
                        json!({"bodies": kicks, "material": look}),
                    )?;
                }
            }
            run(
                "occurrence.ground",
                json!({"occurrence": made["occurrence"], "grounded": true}),
            )?;
            // The cabinets on the frame: each grounded one moved up by its own height to go; one
            // held to its neighbour goes with it.
            let mut raised = Map::new();
            for (cabinet, floor) in cabinets.iter().zip(&floors) {
                // to the micrometre: a board with holes measures a hair off
                let up = ((lift - floor) * 1e3).round() / 1e3;
                let (_, _, grounded) = edit::placement(&tree, cabinet)?;
                if grounded && up.abs() > 1e-6 {
                    run(
                        "occurrence.move",
                        json!({"occurrence": format!("{cabinet}:1"), "space": "world",
                            "translate": [0, 0, up], "move_grounded": true}),
                    )?;
                }
                raised.insert(cabinet.clone(), json!(up));
            }
            // Each must stand on the frame now: one held to a cabinet that is not on it (or
            // not grounded and held by nothing) did not move, and the run is refused.
            let now = measured(body_names(run)?, &cabinets, run)?;
            let (_, after) = base::plans(&now, &cabinets)?;
            for (cabinet, floor) in cabinets.iter().zip(after) {
                check(
                    (floor - lift).abs() < 0.5,
                    &format!("`{cabinet}` did not go up onto the base: it is held to a cabinet that is not on it, or stands loose; pick that cabinet too, or ground `{cabinet}`"),
                )?;
            }
            // Connector bolts through the sides that touch (#198), and screws into the frame.
            let had = timeline_names(run)?;
            let holes = base::bolts(&now, &cabinets)?;
            // the frame's boards beside the cabinets, for the screws into it
            let mut both = now.clone();
            let frame = run("inspect.measure", json!({"bodies": summary["bodies"]}))?;
            if let (Some(all), Some(boards)) =
                (both["bodies"].as_array_mut(), frame["bodies"].as_array())
            {
                all.extend(boards.iter().cloned());
            }
            let screws = base::screws(&both, &cabinets, &name);
            let mut wanted = bolt_cuts(&holes);
            // A screw's name holds where it is, so a frame made again with other sizes finds its
            // old holes stale: they are deleted, and the new ones cut.
            for screw in &screws {
                let (bottom, _, _, world) = screw;
                wanted.push((
                    base::screw_name(screw),
                    bottom.clone(),
                    *world,
                    base::SCREW_D,
                ));
            }
            let names: Vec<String> = wanted.iter().map(|w| w.0.clone()).collect();
            let had_names: Vec<&str> = had.iter().map(String::as_str).collect();
            let mut cuts: Vec<(String, Commands)> = Vec::new();
            for cabinet in &cabinets {
                let stale = base::stale_screws(&had_names, &names, cabinet);
                if !stale.is_empty() {
                    cuts.push((
                        cabinet.clone(),
                        vec![("timeline.delete", json!({"features": stale}))],
                    ));
                }
            }
            cut_world(&now, &wanted, &had, cuts, run)?;
            summary["bolts"] = json!(holes.len());
            summary["screws"] = json!(screws.len());
            // Each cabinet on the frame that no neighbour holds is held to the base (#215), so it
            // rides on it and Edit and Apply settings put it back on it.
            let joints = run("joint.list", json!({}))?;
            let tree = run("component.list", json!({}))?;
            for cabinet in &cabinets {
                if !edit::links(&tree, &joints, cabinet).iter().any(|l| l.1) {
                    on_base(&name, cabinet, run)?;
                }
            }
            let mut values = edit::remember("base", &params, &name);
            values[edit::KEY]["cabinets"] = json!(cabinets);
            run(
                "component.metadata.set",
                json!({"component": name, "values": values}),
            )?;
            // its dialog's values, for the hook to fill the dialog when a board of it is picked
            let mut kept = params.clone();
            if let Some(all) = kept.as_object_mut() {
                all.remove("selection");
                all.remove("_existing");
                // Rebuild anyway is the run's tick, not the base's
                all.remove("rebuild_anyway");
                // a timber frame's material is no choice of the field
                if base::timber(&params)?.is_some() {
                    all.remove("material");
                }
            }
            run(
                "_put_blob",
                json!({"name": base::file(&name), "data": kept}),
            )?;
            summary["cabinets"] = json!(cabinets);
            summary["raised"] = Value::Object(raised);
            // what the cabinets the base rebuilt lost (#297): the run says it, as the
            // Apply settings run does
            if !losses.is_empty() {
                let mut lost = Map::new();
                for (name, found) in &losses {
                    lost.insert(name.clone(), found.clone());
                }
                summary["lost"] = Value::Object(lost);
            }
            for (worktop, remembered, under) in &worktops {
                if under.iter().any(|c| cabinets.contains(c)) {
                    let mut again = remembered.clone();
                    again["name"] = json!(worktop);
                    again["selection"] = json!([]);
                    again["_remake"] = json!(true);
                    run("select.clear", json!({}))?;
                    execute("worktop", &again, run)?;
                }
            }
            Ok(summary)
        }
        "worktop" => {
            // A worktop over the selected cabinets, in a component of its own on the origin.
            // Run again it replaces the worktop of that name, and any worktop picked.
            let design = run(
                "document.inspect",
                json!({"bodies": false, "timeline": false}),
            )?;
            let names = body_names(run)?;
            let tree = run("component.list", json!({}))?;
            let components: Vec<&str> = (tree["components"].as_array().into_iter().flatten())
                .filter_map(|c| c["name"].as_str())
                .collect();
            // A component that is a worktop: the cabinets and the values it remembers.
            type Remembered = Option<(Vec<String>, Value)>;
            let mut remembered_as = |component: &str, kind: &str| -> Result<Remembered, String> {
                if !components.contains(&component) {
                    return Ok(None);
                }
                let about = run("component.metadata", json!({"component": component}))?;
                let ours = &about["metadata"][edit::KEY];
                Ok((ours["entry"] == kind).then(|| {
                    let all = ours["cabinets"].as_array().into_iter().flatten();
                    let cabinets = all.filter_map(|c| c.as_str().map(String::from)).collect();
                    (cabinets, ours["params"].clone())
                }))
            };
            let (mut cabinets, mut old) = (Vec::<String>::new(), Vec::<String>::new());
            let (mut kept, mut any_cabinet, mut usable, mut unused) = (None, false, false, None);
            // `_remake`: made again by a Base run, from what it remembers, whatever is selected
            let remake = params["_remake"] == true;
            let picks = match remake {
                true => Vec::new(),
                false => select::picked(params, &design),
            };
            for body in picks {
                // a worktop's piece first: a torsion box's boards read as a cabinet's (#380); a
                // cabinet of its own (`Bench box`, beside a worktop `Bench`) stays a cabinet
                let mut found = false;
                let tops = worktop::owners(&body, &components);
                let own = match (tops.is_empty(), select::owner(&names, &body)) {
                    (false, Some(c)) if components.contains(&c) => {
                        remembered_as(c, "cabinet")?.is_some()
                            || remembered_as(c, "corner")?.is_some()
                    }
                    _ => false,
                };
                for c in tops.into_iter().filter(|_| !own) {
                    if let Some((theirs, values)) = remembered_as(c, "worktop")? {
                        old.push(c.to_string());
                        cabinets.extend(theirs);
                        kept.get_or_insert(values);
                        found = true;
                        break;
                    }
                }
                if found {
                    usable = true;
                    continue;
                }
                if let Some(cabinet) = select::owner(&names, &body) {
                    cabinets.push(cabinet.to_string());
                    (any_cabinet, usable) = (true, true);
                    continue;
                }
                // A board of a base (#239): the cabinets on that base.
                for c in components.iter().filter(|_| !found) {
                    if base::owner(&body, &[base::file(c).as_str()]).is_none() {
                        continue;
                    }
                    if let Some((theirs, _)) = remembered_as(c, "base")? {
                        cabinets.extend(theirs);
                        (any_cabinet, found) = (true, true);
                        break;
                    }
                }
                usable |= found;
                if !found {
                    unused.get_or_insert(body);
                }
            }
            // any other body in the pick is left out, unless nothing else is picked
            if let (false, Some(body)) = (usable, unused) {
                return Err(format!(
                    "`{body}` is not part of a cabinet, a worktop or a base"
                ));
            }
            // Only a worktop picked: made again over its cabinets, its remembered values under
            // the dialog's (which the hook starts at those).
            let mut params = match (kept, any_cabinet) {
                (Some(mut values), false) => {
                    for (key, value) in params.as_object().into_iter().flatten() {
                        if key != "selection" {
                            values[key] = value.clone();
                        }
                    }
                    values
                }
                _ => params.clone(),
            };
            params.as_object_mut().map(|all| all.remove("_remake"));
            // its material and thickness from Woodwork settings, unless it remembers them; a
            // torsion box given none is Birch plywood, as the dialog's default (#380)
            if params["construction"] == "torsion" && params.get("material").is_none() {
                let stored_one = stored["document"]["settings"]["worktop_material"].as_str();
                let sheet = stored_one.filter(|m| material::SHEETS.contains(m));
                params["material"] = json!(sheet.unwrap_or("Birch plywood"));
            }
            settings::design(entry, &mut params, stored);
            let name = params["name"]
                .as_str()
                .unwrap_or("Worktop")
                .trim()
                .to_string();
            let name = match remembered_as(&name, "worktop")? {
                Some((theirs, values)) => {
                    // Run again with nothing picked: as it was made, over the same cabinets.
                    if cabinets.is_empty() {
                        cabinets = theirs;
                        params = values;
                    }
                    old.push(name.clone());
                    name
                }
                None => {
                    let free = kit::free_name(&name, &design);
                    check(
                        !components.contains(&free.as_str()),
                        &format!("name: `{free}` is taken; choose another"),
                    )?;
                    free
                }
            };
            // its saved dialog values are named after its prefix: another worktop's would be taken over
            if let Some(other) = (components.iter()).find(|c| {
                **c != name
                    && worktop::file(c) == worktop::file(&name)
                    && !old.contains(&c.to_string())
            }) {
                if remembered_as(other, "worktop")?.is_some() {
                    return Err(format!(
                        "name: `{name}` would share its saved values with `{other}`; choose another"
                    ));
                }
            }
            params["name"] = json!(name);
            // A top in a sheet material is split to fit the sheet the cut list lays out (#295):
            // its size less the trim each side, in mm, as the settings are now, also
            // over remembered values.
            let cut = &stored["document"]["settings"];
            let sheet = cutlist::SHEETS
                .iter()
                .find(|(n, _)| cut["sheet"] == *n)
                .map_or([2440.0, 1220.0], |(_, size)| *size);
            let trim = cut["trim"].as_f64().unwrap_or(3.0);
            params["_sheet"] = json!(sheet.map(|v| v - 2.0 * trim));
            // A torsion box is a cabinet a piece (#380): Woodwork settings as a new cabinet's,
            // in mm, and the design's parameters, which a box made again keeps.
            if params["construction"] == "torsion" {
                let mut cabinet = json!({"units": "mm"});
                settings::design("cabinet", &mut cabinet, stored);
                // Panel thickness is the Cabinet dialog's (a hook setting): the stored one
                cabinet["thickness"] = json!(settings::panel_thickness(stored));
                params["_cabinet"] = cabinet;
                params["_params"] = design["params"].clone();
            }
            // Only the cabinets under it are measured. A cabinet deleted since a worktop
            // remembered it is left out.
            let measure = measured(names, &cabinets, run)?;
            cabinets.retain(|c| select::named(&measure, c).is_ok());
            let mut seen = std::collections::BTreeSet::new();
            cabinets.retain(|c| seen.insert(c.clone()));
            // Checked before anything is taken away.
            let built = worktop::build(&params, &cabinets, &measure)?;
            let bodies = (measure["bodies"].as_array().into_iter().flatten())
                .filter_map(|b| b["name"].as_str());
            for taken in bodies.filter(|b| !old.iter().any(|w| worktop::piece_of(b, w))) {
                check(
                    !built.1["bodies"]
                        .as_array()
                        .is_some_and(|all| all.contains(&json!(taken))),
                    &format!("name: a body `{taken}` is already in the design; choose another"),
                )?;
            }
            old.sort();
            old.dedup();
            // A board given its own material (Material, Selected parts) keeps it (#397): the
            // old worktop's boards with another than most of them have.
            let theirs: Vec<String> = (measure["bodies"].as_array().into_iter().flatten())
                .filter_map(|b| b["name"].as_str())
                .filter(|b| old.iter().any(|w| worktop::piece_of(b, w)))
                .map(String::from)
                .collect();
            let looks = match theirs.is_empty() {
                true => Value::Null,
                false => run(
                    "inspect.measure",
                    json!({"bodies": theirs, "names_only": false}),
                )?,
            };
            // what the worktop remembers being made of (the first one replaced)
            let made_of = match old.first() {
                Some(top) => {
                    let about = run("component.metadata", json!({"component": top}))?;
                    about["metadata"][edit::KEY]["params"]["material"].clone()
                }
                None => Value::Null,
            };
            let own = worktop::own_materials(&looks, made_of.as_str().unwrap_or("Oak"));
            for component in &old {
                run("component.delete", json!({"component": component}))?;
            }
            // ponytail: made in the active component at world coordinates, so that component
            // must stand on the origin, unturned, as a room component normally does.
            let (mut summary, made) = component(built, &params, "Oak", run)?;
            // The tool's shelf and battens are plywood boards, whatever the worktop is.
            if let Some(parts) = summary["tool"]["bodies"]
                .as_array()
                .filter(|b| !b.is_empty())
            {
                let parts: Vec<String> = parts
                    .iter()
                    .filter_map(|b| b.as_str())
                    .map(String::from)
                    .collect();
                material::assign(run, "Birch plywood", &parts)?;
            }
            let new: Vec<&str> = (summary["bodies"].as_array().into_iter().flatten())
                .filter_map(Value::as_str)
                .collect();
            for (look, bodies) in own {
                let bodies: Vec<String> = (bodies.into_iter())
                    .filter(|b| new.contains(&b.as_str()))
                    .collect();
                if !bodies.is_empty() {
                    material::assign(run, &look, &bodies)?;
                }
            }
            // The cabinet's top (or its rails) gets the opening too, in its own
            // component, so the tool drops through.
            // ponytail: a feature of the cabinet that it does not remember: Edit cabinet makes
            // the top whole again (run Worktop again), and a tool moved on a run again leaves
            // the old opening in the top.
            let cut = &summary["tool"]["cut"];
            if let (Some(cabinet), Some(targets)) = (
                summary["tool"]["cabinet"].as_str(),
                cut["targets"].as_array().filter(|t| !t.is_empty()),
            ) {
                let world = ["min", "max"]
                    .map(|end| [0, 1, 2].map(|i| cut[end][i].as_f64().unwrap_or_default()));
                let tree = run("component.list", json!({}))?;
                let (corner, size) = worktop::local(world, &edit::placement(&tree, cabinet)?.1);
                let args = json!({
                    "length": kit::mm(size[0]), "width": kit::mm(size[1]), "height": kit::mm(size[2]),
                    "corner": corner, "operation": "cut", "targets": targets,
                    "name": format!("{name} tool opening in {cabinet}"),
                });
                inside(cabinet, vec![("solid.box", args)], run)?;
            }
            run(
                "occurrence.ground",
                json!({"occurrence": made["occurrence"], "grounded": true}),
            )?;
            // what the run adds for a torsion box is not remembered: the settings are read again
            for key in ["_cabinet", "_params"] {
                params.as_object_mut().map(|all| all.remove(key));
            }
            let mut values = edit::remember("worktop", &params, &name);
            values[edit::KEY]["cabinets"] = json!(cabinets);
            run(
                "component.metadata.set",
                json!({"component": name, "values": values}),
            )?;
            // its dialog's values, for the hook to fill the dialog when a piece of it is picked
            run(
                "_put_blob",
                json!({"name": worktop::file(&name), "data": worktop::kept(&params)}),
            )?;
            if !old.is_empty() {
                summary["replaced"] = json!(old);
            }
            Ok(summary)
        }
        "cutlist" => {
            // Inches when the design is in inches or feet, else mm.
            let design = run(
                "document.inspect",
                json!({"bodies": false, "timeline": "summary"}),
            )?;
            let imperial = matches!(design["units"].as_str(), Some("in" | "ft"));
            let measure = run("inspect.measure", json!({}))?;
            // The boards are Woodwork's own: a body the user added (a stand-in for a table saw)
            // is none of ours and is not listed (#334). A cabinet's parts are ours by their
            // names, a worktop's pieces and a base's boards by the files we wrote for them, and
            // a body whose name starts with `Worktop` by its name (#340).
            let files: Vec<&str> = (stored["blobs"].as_array().into_iter().flatten())
                .filter_map(|b| b["name"].as_str())
                .collect();
            // A board of the user's standing at an angle (a door drawn open) is measured by
            // its faces, so that it is listed at its size rather than left out.
            let mut measure = measure;
            for name in cutlist::tilted(&measure, &cutlist::left_out(&measure, &files)) {
                let faces = run("model.faces", json!({"body": name}));
                let edges = run("model.edges", json!({"body": name}));
                if let (Ok(faces), Ok(edges)) = (faces, edges) {
                    cutlist::straighten(&mut measure, &name, &faces, &edges);
                }
            }
            let measure = measure;
            let ours = json!({"bodies": cutlist::our_bodies(&measure, &files)});
            // The bodies the cut list leaves out are named, so that nothing disappears
            // without notice (#340): a body the user added is not one of ours.
            let left_out = cutlist::left_out(&measure, &files);
            // the user's own bodies named as Blum hardware, for the PDF's purchase page
            let their_bodies = left_out.clone();
            // The user's own bodies that are boards all the same (a material of their own, thin
            // and solid) are listed with ours, and no longer left out.
            let theirs = cutlist::their_boards(&measure, &left_out);
            // Their lengths of timber (a batten, a post) too, bought by the metre; their round
            // parts (a turned foot) go with the hardware, and their hollow bodies (a drawer box
            // made as one body) are named apart, to be drawn as separate parts.
            let bars = cutlist::theirs(&measure, &left_out, cutlist::Theirs::Bar);
            let rounds = cutlist::theirs(&measure, &left_out, cutlist::Theirs::Round);
            let hollow = cutlist::theirs(&measure, &left_out, cutlist::Theirs::Hollow);
            let names = |bodies: &[&Value]| -> Vec<String> {
                (bodies
                    .iter()
                    .filter_map(|b| b["name"].as_str())
                    .map(String::from))
                .collect()
            };
            let (bar_names, hollow_names) = (names(&bars), names(&hollow));
            // the parts shaped like ours but with no material (a part split off a board loses
            // it): left out still, and named apart so the user gives them one
            let no_material = names(&cutlist::without_material(&measure, &left_out));
            let round_parts = cutlist::round_parts(&rounds);
            // one name off `left_out` for each body listed: a name two bodies share stays
            // named once for the one that is not listed
            let mut left_out = left_out;
            let listed = (theirs.iter().chain(&bars).chain(&rounds).chain(&hollow))
                .filter_map(|b| b["name"].as_str())
                .collect::<Vec<_>>();
            for name in listed {
                if let Some(i) = left_out.iter().position(|n| *n == name) {
                    left_out.remove(i);
                }
            }
            let their_names: Vec<&str> = theirs.iter().filter_map(|b| b["name"].as_str()).collect();
            let mut boards = ours.clone();
            if let Some(list) = boards["bodies"].as_array_mut() {
                list.extend(theirs.into_iter().chain(bars).cloned());
            }
            // ponytail: one more command per turned board, so a design with more than about
            // 250 boards standing at an angle runs into the 256-command limit.
            let mut local = std::collections::BTreeMap::new();
            // A corner cabinet's L boards fill no box, so they are among these: their open
            // corners from the same mesh (`_corners`, drawn in the layouts).
            let (l_boards, mut corners) = (cutlist::l_boards(&design), serde_json::Map::new());
            // A 5 mm mesh: only a board's outer corners are read, exact at any tolerance on flat
            // faces, and a top drilled with hundreds of holes stays under the app's 16384
            // triangles for a plugin (#392).
            for body in cutlist::turned(&ours) {
                let mesh = run("model.mesh", json!({"body": body, "tolerance": 5.0}))?;
                if let Some(corner) =
                    cutlist::open_corner(&mesh).filter(|_| l_boards.contains(&body))
                {
                    corners.insert(body.clone(), json!(corner));
                }
                local.insert(body, cutlist::extents(&mesh));
            }
            let mut params = params.clone();
            settings::design(entry, &mut params, stored);
            // The worktop stock's size: the first worktop's (by name) that keeps one (#397), else
            // what Woodwork settings stored before, else 3000 x 610.
            // ponytail: one stock size for the whole cut list, not one per worktop
            let blobs: Vec<&str> = (stored["blobs"].as_array().into_iter().flatten())
                .filter_map(|b| b["name"].as_str())
                .collect();
            // with the bodies' names: the views draw each top component as an assembly
            let tree = run("component.list", json!({"compact": true, "bodies": true}))?;
            let mut tops: Vec<&str> = (tree["components"].as_array().into_iter().flatten())
                .filter_map(|c| c["name"].as_str())
                .filter(|c| blobs.contains(&worktop::file(c).as_str()))
                .collect();
            tops.sort();
            let kept = match tops.first() {
                Some(top) => run("_get_blob", json!({"name": worktop::file(top)}))?,
                None => Value::Null,
            };
            let old = &stored["document"]["settings"];
            let [length, depth] = worktop::stock(&kept).unwrap_or([
                old["worktop_stock_length"].as_f64().unwrap_or(3000.0),
                old["worktop_stock_depth"].as_f64().unwrap_or(610.0),
            ]);
            params["_stock_length"] = json!(length);
            params["_stock_depth"] = json!(depth);
            params["_notched"] = json!(cutlist::notched(&design));
            params["_grooved"] = json!(cutlist::grooved(&design));
            params["_fingered"] = json!(cutlist::fingered(&design));
            params["_corners"] = Value::Object(corners);
            // the bodies the list leaves out, for the reply to name (#340)
            params["_left_out"] = json!(left_out);
            // the user's own boards, whose material's grain is guessed by its name
            params["_theirs"] = json!(their_names);
            params["_bars"] = json!(bar_names);
            params["_hollow"] = json!(hollow_names);
            params["_no_material"] = json!(no_material);
            let params = &params;
            let mut list = cutlist::cutlist(&boards, &local, imperial, params)?;
            // The listed boards' boxes, for the views that open a PDF; `save` takes them out
            // of the reply.
            let pdf_file = cutlist::file_name(entry, params)?
                .is_some_and(|name| name.to_lowercase().ends_with(".pdf"));
            if pdf_file && params["format"] != "labels" {
                list["_views"] = pdf::views::of(&boards["bodies"], &tree);
            }
            list["hardware"] = cutlist::hardware(&ours, &local, &design);
            list["blum"] = blum::purchase(&list["hardware"], &measure, &their_bodies);
            if let Some(items) = list["hardware"].as_array_mut() {
                items.extend(round_parts);
            }
            // Doors that meet another cabinet's front when both are open (#140), also in the CSV.
            // Every body counts here, ours or not (#334): the front beside a cabinet is often the
            // user's own panel, and that is what the door swings into.
            let clashes = cutlist::clashes(&measure, &design);
            if let Some(text) = list["csv"].as_str() {
                list["csv"] = json!(format!("{text}{}", cutlist::clash_csv(&clashes)));
            }
            list["clashes"] = json!(clashes);
            // Prices from Woodwork settings: the estimate, and what has no price yet (#56).
            let prices = params["prices"].as_str().unwrap_or_default();
            list["cost"] = cost::estimate(&list, prices)?;
            if !prices.trim().is_empty() {
                let csv = cost::csv(&list["cost"]);
                if let Some(text) = list["csv"].as_str().map(|t| t.to_string() + &csv) {
                    list["csv"] = json!(text);
                }
            }
            if params["format"] == "dxf" && cutlist::file_name(entry, params)?.is_some() {
                // Refuse known problems before spending the command budget on hole extraction.
                cutlist::check_export(&list, true)?;
                // The holes of each drilled board, for the DXF files: one command a board.
                // ponytail: past the 256-command limit (less what this run used) the rest of
                // the boards are named in `dxf_holes_skipped` and block the whole export.
                let mut left = 256usize.saturating_sub(4 + local.len());
                // ponytail: the user's own boards are not among `ours`, so their DXF has an
                // outline with no holes.
                let drilled = |name: &str| {
                    let all = ours["bodies"].as_array().into_iter().flatten();
                    all.into_iter().any(|b| {
                        b["name"] == name && b["face_types"]["cylinder"].as_u64() > Some(0)
                    })
                };
                let (mut into_edge, mut skipped) = (0, Vec::new());
                let layouts = list["layouts"].as_array_mut().into_iter().flatten();
                for part in layouts.flat_map(|l| l["parts"].as_array_mut().into_iter().flatten()) {
                    let name = part["part"].as_str().unwrap_or_default().to_string();
                    if !drilled(&name) {
                        continue;
                    }
                    if left == 0 {
                        skipped.push(name);
                        continue;
                    }
                    left -= 1;
                    let faces = run("model.faces", json!({"body": name}))?;
                    let (holes, edge) = dxf::holes(&faces, part);
                    part["holes"] = json!(holes);
                    into_edge += edge;
                }
                list["dxf_edge_holes"] = json!(into_edge);
                if !skipped.is_empty() {
                    list["dxf_holes_skipped"] = json!(skipped);
                }
            }
            Ok(list)
        }
        "drawing" => {
            // A sheet per cabinet in the drawing Woodwork; a cabinet drawn again gets a new one.
            // All: only the cabinets whose sheet would change, and as many as fit in this run.
            let start = now();
            let used = std::cell::Cell::new(0);
            let run = &mut |command: &str, args: Value| {
                used.set(used.get() + 1);
                run(command, args)
            };
            let design = run(
                "document.inspect",
                json!({"bodies": false, "timeline": "summary"}),
            )?;
            let mut measure = run("inspect.measure", json!({}))?;
            // the board list notes them as the cut list does
            measure["notched"] = json!(cutlist::notched(&design));
            measure["grooved"] = json!(cutlist::grooved(&design));
            measure["fingered"] = json!(cutlist::fingered(&design));
            let names = match params["scope"].as_str().unwrap_or("selected") {
                "selected" => {
                    vec![select::cabinet(&select::picked(params, &design), &measure)?.name]
                }
                "all" => drawing::cabinets(&measure),
                _ => return Err("scope must be selected or all".into()),
            };
            check(!names.is_empty(), "the design has no cabinets")?;
            // An open door's board is measured in its own component, as the cut list does.
            let turned: Vec<String> = (cutlist::turned(&measure).into_iter())
                .filter(|b| {
                    select::owner(&measure, b).is_some_and(|c| names.iter().any(|n| n == c))
                })
                .collect();
            drawing::budget(turned.len())?;
            let tree = run("component.list", json!({"compact": true}))?;
            let joints = run("joint.list", json!({}))?;
            let mut local = std::collections::BTreeMap::new();
            for body in turned {
                let mesh = run("model.mesh", json!({"body": body, "tolerance": 5.0}))?;
                local.insert(body, cutlist::extents(&mesh));
            }
            // Worked out before the drawing is opened, which holds the model's commands back.
            let sheets: Vec<drawing::Steps> = (names.iter())
                .map(|name| drawing::sheet(&measure, &local, &tree, &joints, name))
                .collect::<Result<_, _>>()?;
            let list = run("drawing.list", json!({}))?;
            let found = (list["drawings"].as_array().into_iter().flatten())
                .find(|d| d["name"] == drawing::DRAWING);
            // In mm, as the board list, also in a design in inches (a drawing follows its
            // template's units, and the user may have changed them).
            let opened = match found {
                Some(found) => {
                    let opened = run("drawing.open", json!({"drawing": found["id"]}))?;
                    run("drawing.set", json!({"units": "mm"}))?;
                    opened
                }
                None => run(
                    "drawing.create",
                    json!({"name": drawing::DRAWING, "template": "iso-a3-assembly", "units": "mm"}),
                )?,
            };
            let all = params["scope"] == "all";
            let mut todo = (names.iter().zip(sheets))
                .map(|(name, steps)| (name, drawing::fingerprint(&steps), steps))
                .filter(|(name, print, _)| !all || !drawing::up_to_date(&opened, name, print))
                .peekable();
            let (mut drawn, mut gone, mut noted) = (Vec::new(), Vec::new(), json!({}));
            // A title block that does not weigh the cabinet, or each open of the drawing does.
            // ponytail: the first sheet's block, the template's unless the user changed it.
            let block = (opened["sheets"][0]["title_block"].is_object())
                .then(|| drawing::unweighed(&opened["sheets"][0]["title_block"]));
            // At least one sheet a run, so that running it again always gets on.
            while let Some((name, print, steps)) = todo.next_if(|(_, _, steps)| {
                let elapsed = now().saturating_sub(start);
                drawn.is_empty() || drawing::fits(elapsed, used.get(), steps.len() + 1)
            }) {
                let mut ids = std::collections::BTreeMap::new();
                ids.insert("source".to_string(), opened["sources"][0]["id"].clone());
                for (command, mut args, keep) in steps {
                    if let (true, Some(block)) = (command == "drawing.sheet.add", block.as_ref()) {
                        args["title_block"] = block.clone();
                    }
                    let reply = run(command, drawing::fill(&args, &ids))?;
                    if !keep.is_empty() {
                        let id = reply.get("view").unwrap_or(&reply["sheet"]);
                        ids.insert(keep.to_string(), id.clone());
                    }
                }
                // Its old sheet goes now, so a run that stops leaves one sheet a cabinet.
                for sheet in drawing::stale(&opened, std::slice::from_ref(name), false) {
                    run(
                        "drawing.sheet.delete",
                        json!({"sheet": sheet, "contents": "delete"}),
                    )?;
                    gone.push(sheet);
                }
                if let Some(id) = ids["sheet"].as_str() {
                    noted[id] = json!(print);
                }
                drawn.push(name.clone());
            }
            let remaining: Vec<String> = todo.map(|(name, _, _)| name.clone()).collect();
            for sheet in drawing::stale(&opened, &[], found.is_none()) {
                run(
                    "drawing.sheet.delete",
                    json!({"sheet": sheet, "contents": "delete"}),
                )?;
            }
            // The fingerprints of the sheets still there, and of those just drawn.
            let old = opened["properties"][drawing::KEY].as_object().cloned();
            for (id, print) in old.into_iter().flatten() {
                let kept = (opened["sheets"].as_array().into_iter().flatten())
                    .any(|s| s["id"] == id.as_str() && !gone.contains(&s["id"]));
                if kept && noted.get(&id).is_none() {
                    noted[id] = print;
                }
            }
            run(
                "drawing.properties.set",
                json!({"key": drawing::KEY, "value": noted}),
            )?;
            run("drawing.close", json!({}))?;
            let s = |n: usize| if n == 1 { "" } else { "s" };
            let message = match (drawn.len(), remaining.len()) {
                (0, 0) => "All sheets were up to date".to_string(),
                (d, 0) if d == names.len() => format!("Drew {d} sheet{}", s(d)),
                (d, 0) => format!("Drew {d} sheet{}; the rest were up to date", s(d)),
                (d, r) => format!(
                    "Drew {d} of {} sheets; run Drawing again for the rest",
                    d + r
                ),
            };
            Ok(
                json!({"drawing": drawing::DRAWING, "sheets": drawn, "remaining": remaining,
                      "message": message}),
            )
        }
        // `settings` (no manifest entry: the unit tests) and one entry a section, one storage
        "settings" | "settings-general" | "settings-fronts" | "settings-doors"
        | "settings-drawers" | "settings-plinth" | "settings-joinery" | "settings-cutlist"
        | "settings-display" => {
            let stored = run("storage.get", json!({}))?;
            run(
                "storage.patch",
                json!({"patch": settings::patch(params, &stored)?}),
            )?;
            let stored = run("storage.get", json!({}))?;
            // See-through boards: our materials made so, or solid again, now.
            let changed = material::see_through(run, material::opacity(&stored))?;
            // Settings only stores them: Apply settings builds cabinets again with them.
            Ok(json!({"settings": stored["document"]["settings"], "see_through": changed}))
        }
        // Apply settings (a job, 0.48): the cabinets picked in its field, or every one when it
        // is empty (not the design's selection, which a script may have left), built again with
        // the settings or as each was made, with progress per cabinet and no 30 s limit.
        "rebuild" => {
            // The host checks this entry, as it has a dialog hook: a call that leaves the
            // selection out is refused there ("Woodwork: is required"), as the hook cannot
            // fill it in. The check here is a second line of defence: such a call must not
            // be read as every cabinet (#335). Only an explicit `[]` means every cabinet.
            let picked = params["selection"].as_array().ok_or(
                "Pick a part of each cabinet to apply the settings to, or send [] for every cabinet",
            )?;
            let stored = run("storage.get", json!({}))?;
            let all = picked.is_empty();
            apply(params, &stored, all, params["with"] != "made", run)
        }
        _ => Err(format!("unknown entry `{entry}`")),
    }
}

/// What the build would refuse in the Cabinet dialog's own fields (`values`), with the
/// design-wide settings of `storage.get`'s reply filled in as the run does, as the field it is
/// about and the reason: the build's checks (`cabinet::checked`, `corner::checked`), no design
/// read. A corner shape is the corner builder's, its doors `corner_doors`.
fn form_problem(values: &Value, stored: &Value) -> Option<(&'static str, String)> {
    let corner = matches!(values["shape"].as_str(), Some("L-shaped" | "diagonal"));
    let mut p = values.clone();
    if let (true, Some(all)) = (corner, p.as_object_mut()) {
        if let Some(doors) = all.remove("corner_doors") {
            all.insert("doors".into(), doors);
        }
    }
    settings::design(if corner { "corner" } else { "cabinet" }, &mut p, stored);
    let checked = match corner {
        true => corner::checked(&p),
        false => cabinet::checked(&p),
    };
    let (field, why) = settings::problem(&checked.err()?, corner);
    Some((settings::on_cabinet(field), why))
}

/// The dialog hook (`dialog@0.1`): the Cabinet and Corner dialogs' defaults from Woodwork
/// settings. It runs outside a plugin run, so `storage.get` names our plugin. Edit's: the
/// fields the selected cabinet does not take, hidden.
pub fn dialog(entry: &str, values: &Value, run: Run) -> Result<Value, String> {
    // Mode Auto with a door, front, shelf... picked: Edit picked's fields, the new cabinet's
    // hidden (`select::auto`, as the run decides).
    let mut read = None;
    if entry == "cabinet" && values["mode"] == "auto" {
        let design = run(
            "document.inspect",
            json!({"bodies": "names", "timeline": false}),
        );
        let picked = (design.as_ref()).map_or(vec![], |d| select::picked(values, d));
        let auto = (design.as_ref()).map_or(select::Auto::New, |d| select::auto(d, &picked));
        if let select::Auto::Edit(..) = auto {
            let mut edit = values.clone();
            edit["mode"] = json!("edit");
            let mut reply = dialog("cabinet", &edit, run)?;
            for key in edit::NEW_ONLY {
                reply[key] = json!({"visible": false});
            }
            reply["mode"] = json!({ "hint": auto.hint() });
            return Ok(reply);
        }
        read = Some(design.clone()); // read once: the new cabinet's fields below use it too
    }
    if entry == "cabinet" && values["mode"] == "edit" {
        let mut reply = dialog("edit", values, run)?;
        // Cabinet's Shape: a box stays a box (greyed), a corner a corner
        if reply["corner_doors"]["visible"] == false {
            reply["shape"] = json!({"default": "box", "enabled": false});
        }
        return Ok(reply);
    }
    // Drawers (#393): the picked drawer's front height (its cabinet's units) and kind, to
    // change it; with a cabinet picked (no drawer), Add on top. Its stack from the cabinet's
    // file when it has one, else the front's measured height (all are box drawers then).
    // ponytail: a grip edge's front is measured that much lower than the drawer's height
    if entry == "drawers" {
        let picked = match select::picked(values, &Value::Null) {
            p if p.is_empty() => run("_selection", json!({}))
                .map(|d| select::picked(values, &d))
                .unwrap_or_default(),
            p => p,
        };
        let Some(body) = picked.first() else {
            return Ok(json!({}));
        };
        let names = body_names(run)?;
        let Some(cabinet) = select::owner(&names, body) else {
            return Ok(json!({}));
        };
        let n: Option<usize> = (body.strip_prefix(&format!("{cabinet} Drawer ")))
            .and_then(|rest| rest.split(' ').next()?.parse().ok());
        let Some(n) = n else {
            return Ok(json!({"action": {"default": "top"}}));
        };
        let file = run("_get_blob", json!({"name": edit::blob(cabinet)})).unwrap_or_default();
        let scale = if file["units"] == "in" { 25.4 } else { 1.0 };
        let kept = &file["shown"]["drawer_stack"][n - 1];
        let (front, kind) = match kept["front"].as_f64() {
            Some(mm) => (mm, kept["kind"].as_str().unwrap_or("box")),
            None => {
                let fronts = [" Front", " Box front"].map(|f| format!("{cabinet} Drawer {n}{f}"));
                let found = names["bodies"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find_map(|b| fronts.iter().find(|f| b["name"] == f.as_str()).cloned());
                let Some(front) = found else {
                    return Ok(json!({"action": {"default": "change"}}));
                };
                let measure = run("inspect.measure", json!({"bodies": [front]}))?;
                let bbox = &measure["bodies"][0]["bbox"];
                let h =
                    bbox["max"][2].as_f64().unwrap_or(0.0) - bbox["min"][2].as_f64().unwrap_or(0.0);
                (h, "box")
            }
        };
        let front = (front / scale * 1e3).round() / 1e3;
        return Ok(
            json!({"action": {"default": "change"}, "front": {"default": front},
            "kind": {"default": kind}}),
        );
    }
    if entry == "edit" {
        // Kept light, as the hook has 10M fuel and reading a 30-cabinet design's body names and
        // parameters takes most of it: the picked boards from the dialog's field (the design's
        // selection only when it is empty, as for a script), the cabinets from the names of our
        // files (`storage.get`, small), and each picked cabinet's file (#128). A failing hook
        // fails `plugin.run`, so a read that fails hides nothing.
        let field = select::picked(values, &Value::Null);
        let read = |run: Run| {
            run(
                "document.inspect",
                json!({"bodies": "names", "timeline": false}),
            )
        };
        // the design's selection alone (`_selection`)
        let picked = match field.is_empty() {
            true => run("_selection", json!({}))
                .map(|d| select::picked(values, &d))
                .unwrap_or_default(),
            false => field,
        };
        let stored = run("storage.get", json!({"plugin": "woodwork"})).unwrap_or_default();
        let files: Vec<&str> = (stored["blobs"].as_array().into_iter().flatten())
            .filter_map(|b| {
                b["name"]
                    .as_str()?
                    .strip_prefix("edit/")?
                    .strip_suffix(".json")
            })
            .collect();
        // A board's cabinet: the longest of our files' names its name starts with, whose file
        // lists the board's first word (names alone would give "Cabinet 2"'s boards to "Cabinet").
        let Some(body) = picked.first() else {
            return Ok(json!({}));
        };
        let prefix = kit::prefix(body);
        let mut owner: Option<(&str, Value)> = None;
        for &f in &files {
            let longer = owner.as_ref().is_none_or(|(o, _)| f.len() > o.len());
            if !longer || !prefix.strip_prefix(f).is_some_and(|r| r.starts_with('_')) {
                continue;
            }
            let blob = run("_get_blob", json!({"name": format!("edit/{f}.json")}));
            let blob = blob.unwrap_or_default();
            // a file from before the boards' names were kept has no `parts`
            let lists = blob.get("parts").is_none_or(|parts| {
                let word = prefix[f.len() + 1..].split('_').next();
                (parts.as_array().into_iter().flatten()).any(|p| p.as_str() == word)
            });
            if lists {
                owner = Some((f, blob));
            }
        }
        if let Some((f, ours)) = owner {
            if let (Some(entry), Some(shown)) = (ours["entry"].as_str(), ours["shown"].as_object())
            {
                // its sizes as they are in the design now, in the cabinet's units
                let names: Vec<String> = (edit::SHOWN_SIZES.iter())
                    .map(|k| format!("{f}_{k}"))
                    .collect();
                let found = run("_params", json!({ "names": names })).unwrap_or_default();
                let scale = if ours["units"] == "in" { 25.4 } else { 1.0 };
                let mut sizes = Map::new();
                for (key, name) in edit::SHOWN_SIZES.iter().zip(&names) {
                    if let Some(mm) = found[name].as_f64() {
                        sizes.insert(key.to_string(), json!((mm / scale * 1e4).round() / 1e4));
                    }
                }
                let mut reply = edit::fields(entry, shown, &sizes, edit::spec(&ours));
                // A change the build would refuse, said on its field (as for a new cabinet);
                // only when the cabinet as it is passes, so a field the change does not touch is
                // never blamed.
                let mut now = shown.clone();
                now.extend(sizes);
                now.insert("name".into(), json!(f));
                now.insert("units".into(), ours["units"].clone());
                let remembered = json!({"entry": entry, "spec": edit::spec(&ours), "params": now});
                let checked = |changes: &Value| {
                    let (entry, p) = edit::merge(&remembered, changes, &json!({}))?;
                    match entry.as_str() {
                        "corner" => corner::checked(&p),
                        _ => cabinet::checked(&p),
                    }
                };
                let changes = edit::unshown(&edit::taken(entry, values));
                if let (Ok(()), Err(why)) = (checked(&json!({})), checked(&changes)) {
                    let (field, why) = settings::problem(&why, entry == "corner");
                    let text = format!("{why}: nothing is changed or previewed until this is");
                    reply[settings::on_cabinet(field)]["hint"] = json!(text);
                }
                return Ok(reply);
            }
        }
        // A cabinet made before has no file: only the other kind's fields are hidden, and the
        // run then writes its file (nothing built).
        let Ok(design) = read(run) else {
            return Ok(json!({}));
        };
        return Ok(edit::hidden(values, &design));
    }
    // Base (#239): a board of a base picked fills the dialog with that base's values.
    if entry == "base" {
        let field = select::picked(values, &Value::Null);
        let picked = match field.is_empty() {
            true => run("_selection", json!({}))
                .map(|d| select::picked(values, &d))
                .unwrap_or_default(),
            false => field,
        };
        let stored = run("storage.get", json!({"plugin": "woodwork"})).unwrap_or_default();
        let files: Vec<&str> = (stored["blobs"].as_array().into_iter().flatten())
            .filter_map(|b| b["name"].as_str())
            .filter(|n| n.starts_with("base/"))
            .collect();
        let Some(base) = picked.iter().find_map(|b| base::owner(b, &files)) else {
            return Ok(json!({}));
        };
        let kept = run("_get_blob", json!({"name": format!("base/{base}.json")}));
        return Ok(kept.map_or(json!({}), |k| base::fields(&k)));
    }
    // Worktop: a piece of a worktop picked fills the dialog with that worktop's values.
    if entry == "worktop" {
        let field = select::picked(values, &Value::Null);
        let picked = match field.is_empty() {
            true => run("_selection", json!({}))
                .map(|d| select::picked(values, &d))
                .unwrap_or_default(),
            false => field,
        };
        let stored = run("storage.get", json!({"plugin": "woodwork"})).unwrap_or_default();
        let files: Vec<&str> = (stored["blobs"].as_array().into_iter().flatten())
            .filter_map(|b| b["name"].as_str())
            .filter(|n| n.starts_with("worktop/"))
            .collect();
        // the material, thickness and stock as Woodwork settings stored them before #397
        let mut reply = settings::worktop_fields(values, &stored);
        let Some(file) = picked.iter().find_map(|b| worktop::file_owner(b, &files)) else {
            return Ok(reply);
        };
        // only a worktop that is still in the design (a deleted or renamed one leaves its
        // file): its body, or its first piece, is there, or their torsion box's top (#380)
        let design = run(
            "document.inspect",
            json!({"bodies": "names", "timeline": false}),
        )
        .unwrap_or_default();
        let live = |name: &str| {
            let there = |body: String| {
                design["bodies"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|b| *b == body)
            };
            (picked.iter()).any(|b| worktop::piece_of(b, name))
                && [name.to_string(), format!("{name} 1")]
                    .into_iter()
                    .any(|piece| there(format!("{piece} box Top")) || there(piece))
        };
        let kept = run("_get_blob", json!({"name": file}));
        // a worktop saved before #397 has none of those: the stored ones stand for them
        if let Some(k) = kept.ok().filter(|k| k["name"].as_str().is_some_and(live)) {
            for (key, field) in worktop::fields(&k).as_object().into_iter().flatten() {
                reply[key] = field.clone();
            }
        }
        return Ok(reply);
    }
    let stored = run("storage.get", json!({"plugin": "woodwork"}))?;
    // Apply settings: which cabinets the picked parts are, from our files' names (`storage.get`,
    // small: no design read for the 10M fuel), as the run resolves them.
    if entry == "rebuild" {
        let files: Vec<String> = (stored["blobs"].as_array().into_iter().flatten())
            .filter_map(|b| {
                b["name"]
                    .as_str()?
                    .strip_prefix("edit/")?
                    .strip_suffix(".json")
            })
            .map(String::from)
            .collect();
        let picked = select::picked(values, &Value::Null);
        return Ok(json!({"selection": {"hint": select::applies_to(&files, &picked)}}));
    }
    let mut reply = settings::fields(entry, values, &stored);
    // A combination the build refuses (Doors 3 without dividers, ...), said at once on its
    // field, as the preview then shows nothing: the build's own checks of the fields, with the
    // design-wide settings filled in as the run does (no design read).
    if entry == "cabinet" {
        if let Some((field, why)) = form_problem(values, &stored) {
            reply[field]["hint"] = json!(format!(
                "{why}: nothing is made or previewed until this is changed"
            ));
        }
    }
    // Woodwork settings: a size out of bounds, or settings a new cabinet would refuse, said on
    // the field of this dialog it is about (another section's is not shown here).
    if entry == "settings" || entry.starts_with("settings-") {
        if let Some((field, why)) = settings::trouble(values, &stored) {
            if let Some(patch) = reply.get_mut(&field).filter(|f| f.is_object()) {
                patch["hint"] = json!(format!("{why}: new cabinets would be refused"));
            }
        }
    }
    // Match selected: Yes when a cabinet is picked, hidden when none is. A second read, a few
    // ms on the sample kitchen; if it fails, the field stays as it is.
    if entry == "cabinet" {
        let design = read.unwrap_or_else(|| {
            run(
                "document.inspect",
                json!({"bodies": "names", "timeline": false}),
            )
        });
        if let Ok(design) = design {
            reply["match"] = settings::matching(values, &design);
            if let Some(all) = reply.as_object_mut() {
                all.extend(settings::matched_sizes(values, &design));
            }
            // A sketch line or a free edge selected (#212): Place Along a line, on it. Answered
            // whatever Place is now, as a reply that drops a value puts the field back; a field
            // the user changed keeps theirs.
            if let Some(pick) = line::from_selection(values, &design) {
                reply["place"] = json!({ "default": "line" });
                reply["line"] = json!({ "default": [pick] });
                // the other field Along a line shows that has no default: none (a script that
                // left Place out is checked with it)
                reply["height_line"] = json!({ "default": [] });
                reply["depth_line"] = json!({ "default": [] });
            }
            // Mode Auto, a new cabinet (`select::auto`): the Edit fields hidden, and the
            // hint says so. (The hook cannot set Mode: a reply that does is refused whole.)
            if values["mode"] == "auto" {
                let picked = select::picked(values, &design);
                reply["mode"] = json!({"hint": select::auto(&design, &picked).hint()});
                for key in edit::EDIT_ONLY {
                    reply[key] = json!({"visible": false});
                }
            }
        }
    }
    Ok(reply)
}

/// The longest message the app takes in its log from a plugin is 1024 bytes: a longer one stops
/// the plugin whole. A message is cut to `LOG_MAX` bytes on a character boundary, with "…".
pub const LOG_MAX: usize = 1000;

/// `text` in at most `max` bytes: whole when it fits, else cut (UTF-8 safe) and ended with "…".
pub fn cut(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut end = max.saturating_sub("…".len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

/// `message` as the log takes it: at most `LOG_MAX` bytes.
pub fn log_line(message: &str) -> String {
    cut(message, LOG_MAX)
}

/// Names for a message, as many as fit in `budget` bytes, then "… (+N)" for the rest: at most
/// `budget` bytes and the count. A first name longer than the budget is cut to it.
pub fn some_names(names: &[&str], budget: usize) -> String {
    let mut said = String::new();
    for (i, name) in names.iter().enumerate() {
        let next = match i {
            0 => cut(name, budget),
            _ => format!(", {name}"),
        };
        if i > 0 && said.len() + next.len() > budget {
            return format!("{said}… (+{})", names.len() - i);
        }
        said += &next;
    }
    said
}

#[cfg(test)]
mod tests;

#[cfg(target_arch = "wasm32")]
mod guest {
    wit_bindgen::generate!({ path: "wit", world: "woodwork" });

    use craft::plugin::types::{FieldFailure, PluginError};

    struct Woodwork;

    fn invalid(reason: String) -> PluginError {
        PluginError::InvalidInput(FieldFailure {
            field: "params".into(),
            reason,
        })
    }

    fn run(command: &str, args: serde_json::Value) -> Result<serde_json::Value, String> {
        // Our files in the design (`storage@0.1`): JSON, a missing file read as null.
        if command == "_put_blob" {
            let (name, data) = (
                args["name"].as_str().unwrap_or_default(),
                args["data"].to_string(),
            );
            craft::plugin::storage::put_blob(name, data.as_bytes(), false, false)
                .map_err(|e| format!("{command}: {e:?}"))?;
            return Ok(serde_json::Value::Null);
        }
        if command == "_get_blob" {
            let name = args["name"].as_str().unwrap_or_default();
            let bytes = craft::plugin::storage::get_blob(Some("woodwork"), name, 0, 16 * 1024)
                .map_err(|e| format!("{command}: {e:?}"))?;
            return Ok(serde_json::from_slice(&bytes).unwrap_or_default());
        }
        // The design's selection, from `document.inspect`, whose other keys are not parsed: they
        // are every parameter (78 KB in a 30-cabinet design), costly for the 10M fuel of a hook.
        if command == "_selection" {
            let args = serde_json::json!({"bodies": false, "timeline": false});
            let reply = craft::plugin::commands::run("document.inspect", &args.to_string())
                .map_err(|e| format!("{command}: {e:?}"))?;
            let at = reply.rfind("\"selection\"").ok_or("no selection")?;
            let rest = reply[at + 11..].trim_start().trim_start_matches(':');
            let mut values = serde_json::Deserializer::from_str(rest).into_iter();
            let selection: serde_json::Value = values
                .next()
                .ok_or("no selection")?
                .map_err(|e| e.to_string())?;
            return Ok(serde_json::json!({ "selection": selection }));
        }
        // Some parameters' values (mm) by name, from `document.inspect`'s reply without parsing it.
        if command == "_params" {
            let args2 = serde_json::json!({"bodies": false, "timeline": false});
            let reply = craft::plugin::commands::run("document.inspect", &args2.to_string())
                .map_err(|e| format!("{command}: {e:?}"))?;
            let mut found = serde_json::Map::new();
            for name in args["names"].as_array().into_iter().flatten() {
                let Some(name) = name.as_str() else { continue };
                if let Some(v) = crate::kit::param_value(&reply, name) {
                    found.insert(name.into(), v.into());
                }
            }
            return Ok(serde_json::Value::Object(found));
        }
        // A job's step (`apply`): the operations panel's bar and name.
        if command == "_progress" {
            let fraction = args["fraction"].as_f64().unwrap_or(0.0) as f32;
            let message = args["message"].as_str().unwrap_or_default();
            craft::plugin::control::progress(fraction, &crate::fr_ui::text(message));
            return Ok(serde_json::Value::Null);
        }
        let reply =
            craft::plugin::commands::run(command, &args.to_string()).map_err(|e| match e {
                PluginError::CommandFailed(f) => format!("{}: {}", f.command, f.reason),
                other => format!("{command}: {other:?}"),
            })?;
        serde_json::from_str(&reply).map_err(|e| format!("{command}: bad reply: {e}"))
    }

    impl exports::craft::plugin::dialog_provider::Guest for Woodwork {
        fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
            let values = serde_json::from_str(&values).map_err(|e| invalid(e.to_string()))?;
            let mut reply = crate::dialog(&entry, &values, &mut run)
                .map_err(|e| invalid(crate::fr_ui::text(&e)))?;
            crate::fr_ui::reply(&mut reply);
            Ok(reply.to_string())
        }
    }

    impl exports::craft::plugin::entry::Guest for Woodwork {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params = serde_json::from_str(&params).map_err(|e| invalid(e.to_string()))?;
            let mut result = crate::execute(&entry, &params, &mut run)
                .map_err(|e| invalid(crate::fr_ui::text(&e)))?;
            let mut write = |folder: &str, name: &str, data: &[u8]| {
                craft::plugin::files::write_file(folder, name, data).map_err(|e| format!("{e:?}"))
            };
            crate::save(&entry, &params, &mut result, &mut write)
                .map_err(|e| invalid(crate::fr_ui::text(&e)))?;
            // The app's status line only says Done: the message goes to its log too.
            if let Some(message) = result["message"].as_str() {
                craft::plugin::log::log(
                    craft::plugin::log::Level::Info,
                    &crate::log_line(&crate::fr_ui::text(message)),
                );
            }
            Ok(result.to_string())
        }
    }

    export!(Woodwork);
}
