use super::*;
use npc::tests::actors;

fn castle(w: &mut InteractiveWorld, s: &mut save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, r) = arrive(w, s, 5024, (496, 87));
    // The usual conversation anchor is blocked for drops. Stand beside it.
    let floor = (495..=497)
        .flat_map(|x| (86..=88).map(move |y| (x, y)))
        .find(|&tile| w.debug_collision(tile).is_some_and(|cell| cell.standable))
        .unwrap();
    praetor::at(&mut w, floor);
    (w, r)
}

#[test]
#[ignore = "requires installed UAP and the isolated Return to Praetor save"]
fn installed_m174_u19_examination_and_possession() {
    let mut s = checkpoint(RETURN);
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, WRECK);
    r.use_container(&mut w, inventory::parse_id(CHEST).unwrap())
        .unwrap();
    r.transfer(&mut w, AMULET, CHEST, "player", None).unwrap();
    (w, r) = castle(&mut w, &mut s);
    assert!(!w.script_state().global_flag(2696));
    strongbox::alternative(&mut w, |w| {
        r.examine_backpack_item(w, AMULET).unwrap();
        talk(w, &mut r, 1005, &[2, 19, 148]);
        hand_in(w, &mut r);
    });
    talk(&mut w, &mut r, 1005, &[2]);
    assert!(!offered(&w, 19));
    replies(&mut w, &mut r, &[21]);
    r.examine_backpack_item(&mut w, AMULET).unwrap();
    assert!(w.script_state().global_flag(2696));
    // Knowing the amulet's history unlocks the news even without possession.
    r.drop_item(&mut w, AMULET).unwrap();
    let gold = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1005, &[3, 40, 148]);
    assert!(!offered(&w, 153) && offered(&w, 154));
    replies(&mut w, &mut r, &[154]);
    assert_eq!(w.inventory_counters()[0], gold);
}

fn hand_in(w: &mut InteractiveWorld, r: &mut InventoryReader) -> String {
    let prince = actors(w, Event::Dialogue, 1005)[0].key();
    let gold = w.inventory_counters()[0];
    let reaction = w.reaction_delta(&prince);
    assert!(offered(w, 153) && offered(w, 154));
    replies(w, r, &[153]);
    assert!(w.conversation().is_none());
    // Both the response and its floating thank-you award 500 gold.
    assert_eq!(w.inventory_counters()[0], gold + 1000);
    assert_eq!(w.reaction_delta(&prince), reaction + 10);
    let item = w.inspect_item_owner(r.resources(), AMULET).unwrap();
    assert_eq!(item["current"]["id"], prince);
    assert_eq!(w.farewell().unwrap().1, 156);
    prince
}

#[test]
#[ignore = "requires installed UAP and the isolated M174 report checkpoint"]
fn installed_m174_u19_return_before_report() {
    let mut s = auguste::report();
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = castle(&mut w, &mut s);
    assert!(w.script_state().global_flag(2696));
    status(&w, 1001, Status::Achieved);
    status(&w, 1002, Status::Unknown);
    export(&w, &mut s, "Return Aria's amulet");
    let before = w.character_statistics().base;
    let gold = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1005, &[3, 38, 148]);
    let prince = hand_in(&mut w, &mut r);
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "Amulet returned");
    s = store.load("auto").unwrap();
    std::fs::remove_dir_all(store.directory()).unwrap();
    (w, r) = restore(&s);
    let item = w.inspect_item_owner(r.resources(), AMULET).unwrap();
    assert_eq!(item["current"]["id"], prince);
    export(&w, &mut s, "Auguste in mourning");
    talk(&mut w, &mut r, 1005, &[5]);
    assert_eq!(w.inventory_counters()[0], gold + 1000);
    assert_eq!(w.character_statistics().base[18..=19], before[18..=19]);
    status(&w, 1001, Status::Achieved);
    status(&w, 1002, Status::Unknown);
    (w, r) = arrive(&mut w, &mut s, 5070, (203, 224));
    export(&w, &mut s, "Report without amulet");
    talk(&mut w, &mut r, 1000, &[311]);
    assert!(offered(&w, 193) && offered(&w, 194));
    replies(&mut w, &mut r, &[193, 198, 200]);
    status(&w, 1001, Status::Completed);
    status(&w, 1002, Status::Unknown);
    assert_eq!(w.inventory_counters()[0], gold + 1250);
}

#[test]
#[ignore = "requires installed UAP and the isolated M174 report checkpoint"]
fn installed_m174_u19_news_and_bargaining() {
    let mut s = auguste::report();
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = castle(&mut w, &mut s);
    let gold = w.inventory_counters()[0];
    // The price of the news is independent of the reward for the amulet.
    for (ranks, ask, reveal, price) in [(0, 254, 264, 100), (3, 253, 268, 200), (4, 255, 272, 300)]
    {
        strongbox::alternative(&mut w, |w| {
            w.cache.inventory.character.set_base_stat(7, 18).unwrap();
            praetor::skill(w, 9, ranks);
            talk(w, &mut r, 1005, &[3, 38, 150, ask]);
            if ask == 254 {
                // A failed 300-gold demand gets a counteroffer of 100.
                replies(w, &mut r, &[259]);
            }
            assert_eq!(w.inventory_counters()[0], gold);
            replies(w, &mut r, &[reveal]);
            assert_eq!(w.inventory_counters()[0], gold + price);
            if price == 300 {
                hand_in(w, &mut r);
            } else {
                replies(w, &mut r, &[154]);
                assert_eq!(w.inventory_counters()[0], gold + price);
            }
        });
    }
    talk(&mut w, &mut r, 1005, &[3, 38, 148, 154]);
    assert_eq!(w.farewell().unwrap().1, 158);
    talk(&mut w, &mut r, 1005, &[5]);
    let item = w.inspect_item_owner(r.resources(), AMULET).unwrap();
    assert_eq!(item["current"]["kind"], "player");
    assert_eq!(w.inventory_counters()[0], gold);
    status(&w, 1001, Status::Achieved);
    status(&w, 1002, Status::Unknown);
}

#[test]
#[ignore = "requires installed UAP and the isolated M174 report checkpoint"]
fn installed_m174_u19_return_after_report() {
    for revenge in [Status::Unknown, Status::Accepted] {
        let mut s = auguste::report();
        let (mut w, _) = if revenge == Status::Accepted {
            auguste::accuse(&s, 205)
        } else {
            let (mut w, mut r) = restore(&s);
            talk(&mut w, &mut r, 1000, &[311, 193, 198, 200]);
            (w, r)
        };
        let (mut w, mut r) = castle(&mut w, &mut s);
        if revenge == Status::Accepted {
            export(&w, &mut s, "Amulet during revenge");
        }
        talk(&mut w, &mut r, 1005, &[3, 38, 148]);
        let prince = hand_in(&mut w, &mut r);
        status(&w, 1001, Status::Completed);
        status(&w, 1002, revenge);
        if revenge == Status::Accepted {
            crash_site::defeat(&mut w, &mut r, inventory::parse_id(&prince).unwrap(), 1);
            status(&w, 1002, Status::Achieved);
        }
    }
}
