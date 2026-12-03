use super::*;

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
