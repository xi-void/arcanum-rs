use super::*;
use npc::tests::actors;

pub(super) fn report() -> save::State {
    // The Aria replay generates a different slot ID in each isolated store.
    let store = save::Store::user().unwrap();
    let slot = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|slot| {
            slot.metadata
                .as_ref()
                .is_ok_and(|m| m.name == "M174 - Report to Praetor")
        })
        .expect("export the Princess Aria report checkpoint first");
    store.load(&slot.id).unwrap()
}

pub(super) fn accuse(s: &save::State, choice: i32) -> (InteractiveWorld, InventoryReader) {
    let (mut w, mut r) = restore(s);
    status(&w, 1001, Status::Achieved);
    status(&w, 1002, Status::Unknown);
    let before = w.character_statistics().base;
    let gold = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1000, &[311, 194]);
    status(&w, 1001, Status::Completed);
    status(&w, 1002, Status::Unknown);
    assert!(offered(&w, 205) && offered(&w, 206));
    // The accusation cancels the alignment gain for completing 1001.
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.character_statistics().base[19], before[19]);
    replies(&mut w, &mut r, &[choice]);
    assert_eq!(w.inventory_counters()[0], gold);
    (w, r)
}

#[test]
#[ignore = "requires installed UAP and the isolated M174 report checkpoint"]
fn installed_m174_auguste_revenge() {
    let mut s = report();
    let (mut w, mut r) = accuse(&s, 205);
    status(&w, 1002, Status::Accepted);
    export(&w, &mut s, "Revenge accepted");
    talk(&mut w, &mut r, 1000, &[208, 178]);
    status(&w, 1002, Status::Accepted);
    (w, r) = arrive(&mut w, &mut s, 5024, (496, 87));
    let prince = actors(&w, Event::Dialogue, 1005)[0];
    assert_eq!(actors(&w, Event::Dying, 3101), [prince]);
    assert!(!actors(&w, Event::Dying, 2952).contains(&prince));
    export(&w, &mut s, "Confront Auguste");
    crash_site::defeat(&mut w, &mut r, prince, 1);
    status(&w, 1002, Status::Achieved);
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "Auguste dead");
    s = store.load("auto").unwrap();
    (w, _) = restore(&s);
    assert!(w.corpse_tile(prince).is_some());
    status(&w, 1002, Status::Achieved);
    (w, r) = arrive(&mut w, &mut s, 5070, (203, 224));
    export(&w, &mut s, "Report vengeance");
    save_at(&w, &mut s, &store, "Before reporting to Praetor");
    let unpaid = store.load("auto").unwrap();
    let before = w.character_statistics().base;
    let gold = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1000, &[213]);
    assert!(offered(&w, 215) && offered(&w, 216));
    status(&w, 1002, Status::Completed);
    replies(&mut w, &mut r, &[215]);
    save_at(&w, &mut s, &store, "Revenge paid");
    (w, r) = restore(&store.load("auto").unwrap());
    std::fs::remove_dir_all(store.directory()).unwrap();
    talk(&mut w, &mut r, 1000, &[]);
    assert!(w.conversation().is_none());
    status(&w, 1001, Status::Completed);
    status(&w, 1002, Status::Completed);
    assert_eq!(w.inventory_counters()[0], gold + 500);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.character_statistics().base[19], before[19] - 400);

    // Confessing after payment starts combat without undoing the reward.
    (w, r) = restore(&unpaid);
    let king = talk(&mut w, &mut r, 1000, &[213, 216]);
    let king = inventory::parse_id(&king).unwrap();
    assert!(w.cache.inventory.combat.opposing_player(king));
    status(&w, 1002, Status::Completed);
    assert_eq!(w.inventory_counters()[0], gold + 500);

    // S2115 closes unfinished work even if Auguste is already dead.
    (w, r) = restore(&unpaid);
    r.script_kill(&mut w, king, Duration::ZERO).unwrap();
    assert!(w.script_state().global_flag(2686));
    status(&w, 1001, Status::Completed);
    status(&w, 1002, Status::Botched);
    assert_eq!(w.inventory_counters()[0], gold);
}

#[test]
#[ignore = "requires installed UAP and the isolated M174 report checkpoint"]
fn installed_m174_auguste_refusal_and_retraction() {
    let mut s = report();
    let (w, _) = accuse(&s, 206);
    status(&w, 1002, Status::Unknown);
    let (w, _) = accuse(&s, 205);
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "Revenge offered and accepted");
    let accepted = store.load("auto").unwrap();
    for line in [209, 210] {
        let (mut w, mut r) = restore(&accepted);
        status(&w, 1002, Status::Accepted);
        let before = w.character_statistics().base;
        let gold = w.inventory_counters()[0];
        talk(&mut w, &mut r, 1000, &[line]);
        status(&w, 1002, Status::Botched);
        save_at(&w, &mut s, &store, "Revenge retracted");
        (w, _) = restore(&store.load("auto").unwrap());
        status(&w, 1001, Status::Completed);
        status(&w, 1002, Status::Botched);
        assert_eq!(w.inventory_counters()[0], gold);
        assert_eq!(w.character_statistics().base[18..=19], before[18..=19]);
    }
    std::fs::remove_dir_all(store.directory()).unwrap();
}
