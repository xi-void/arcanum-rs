use super::*;

/// Join the two inventory attachments to the winning programs. Count both
/// action arms here. A match still needs a reachable triggerer and branch.
#[test]
#[ignore = "requires ARCANUM_GAME_DIR with campaign prototypes, mobiles and scripts"]
fn installed_item_destruction_census() {
    use crate::{content::character::EquipmentSlot, prototype, sector::objects};

    let mut vfs = Vfs::from_game(
        std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
        crate::vfs::Policy::Ce,
    )
    .unwrap();
    let mut defaults = BTreeMap::new();
    let mut bindings = BTreeMap::<_, Vec<_>>::new();
    let mut counts = [[0; 2]; 2];
    for (kind, prefix, suffix) in [(0, "proto/", ".pro"), (1, "maps/", ".mob")] {
        let paths: Vec<_> = vfs
            .paths_with_prefix(prefix)
            .into_iter()
            .filter(|p| p.ends_with(suffix) && vfs.resolve(p).unwrap().winner().is_some())
            .map(str::to_owned)
            .collect();
        for path in paths {
            let (_, bytes) = read_bounded(&mut vfs, &path, prototype::MAX_PROTOTYPE_BYTES).unwrap();
            let (id, category, art, stats) = if kind == 0 {
                let h = prototype::decode_header(&bytes).unwrap();
                if !(5..=14).contains(&h.object_type) {
                    continue;
                }
                let p = objects::prototype_defaults(&bytes, h.id, h.object_type).unwrap();
                let stats = *p.item.unwrap();
                defaults.insert(h.id.0, (p.inventory_art, stats.clone()));
                (h.id.0, h.object_type, p.inventory_art, stats)
            } else {
                let o = objects::decode_instance(&bytes).unwrap();
                if !(5..=14).contains(&o.category) {
                    continue;
                }
                let (art, stats) = &defaults[&o.prototype.0];
                (
                    o.prototype.0,
                    o.category,
                    o.field(70).and_then(objects::FieldValue::scalar).or(*art),
                    objects::ItemStats::resolve(&o, Some(stats)),
                )
            };
            let slot = EquipmentSlot::ALL
                .into_iter()
                .find(|s| s.accepts(category, art, stats.equipment_flags.unwrap_or_default()));
            counts[kind][usize::from(slot.is_some())] += 1;
            for (event, (number, _)) in [Event::InsertItem, Event::RemoveItem]
                .into_iter()
                .zip(stats.carry_scripts)
            {
                if number > 0 {
                    bindings.entry((number, event)).or_default().push((
                        id,
                        stats.name,
                        slot,
                        path.clone(),
                    ));
                }
            }
        }
    }
    println!("items [ordinary, equippable] by prototype and mobile {counts:?}");
    let mut checked = BTreeSet::new();
    while let Some(((id, event), items)) = bindings.pop_first() {
        let equipment = items.iter().any(|i| i.2.is_some());
        if !checked.insert((id, event, equipment)) {
            continue;
        }
        let program = Script::load(&mut vfs, id).unwrap();
        let rows = &program.code.statements;
        if equipment {
            println!(
                "{event:?} S{id} equipment {}",
                items.iter().filter(|i| i.2.is_some()).count()
            );
        }
        for (i, row) in rows.iter().enumerate() {
            for a in [&row.action, &row.otherwise] {
                if a.opcode == 68 && a.focus(0) == 1 {
                    println!("{event:?} S{id}.{i} {} {items:?}", program.source);
                    assert!(!equipment, "check equipment self-destruction in S{id}.{i}");
                }
                if equipment && matches!(a.opcode, 6 | 7) {
                    let target = a.literal(0).expect("inspect indirect equipment callback");
                    println!("S{id}.{i} refers to S{target}");
                    bindings
                        .entry((target, event))
                        .or_default()
                        .extend_from_slice(&items);
                }
            }
        }
    }
    assert!(counts.iter().flatten().all(|&n| n > 0));
}

/// Static census of the winning resources. Each action arm is an occurrence,
/// even if an earlier statement always returns.
#[test]
#[ignore = "requires ARCANUM_GAME_DIR with original scripts"]
fn installed_scr_opcode_census() {
    let mut vfs = Vfs::from_game(
        std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
        crate::vfs::Policy::Ce,
    )
    .unwrap();
    let paths: Vec<_> = vfs
        .paths_with_prefix("scr/")
        .into_iter()
        .filter(|p| p.ends_with(".scr") && !p[4..].contains('/'))
        .map(str::to_owned)
        .collect();
    let mut totals = BTreeMap::<(&str, u32), (usize, usize)>::new();
    let mut scripts = 0;
    let mut statements = 0;
    for path in paths {
        if vfs.resolve(&path).unwrap().winner().is_none() {
            continue;
        }
        let script = Script::load_path(&mut vfs, &path).unwrap();
        scripts += 1;
        statements += script.code.statements.len();
        let mut present = BTreeSet::new();
        for row in script.code.statements {
            for key in [
                ("condition", row.condition.opcode),
                ("action", row.action.opcode),
                ("action", row.otherwise.opcode),
            ] {
                let count = totals.entry(key).or_default();
                count.0 += 1;
                if present.insert(key) {
                    count.1 += 1;
                }
            }
        }
    }
    assert!(statements > 0);
    println!("{scripts} scripts, {statements} statements");
    println!("family,id,occurrences,scripts");
    for ((family, id), (count, scripts)) in totals {
        println!("{family},{id},{count},{scripts}");
    }
}
