use super::*;
use crate::content::{
    save,
    travel::Clock,
    world::{
        interaction::tests::{pit::write_playtest, save_at, tulla},
        npc::tests::reply,
    },
};

const DOCKS: &str = "000000000000000018f38702cd2c3b110001f96c00000008";
const DEALER: &str = "2:587df96cb91f6b45bb7babede10b2147";
const PACK: &str = "2:bcc0a6f7a5175448ab0910ab80743451";
const WORN: &str = "2:58cbe159cab345498882e6584cee98d7";

#[test]
fn repair_quotes_use_condition_and_only_masters_restore_broken_items() {
    let mut service = Service {
        npc: String::new(),
        response: 0,
        destination: 0,
        quote: "Repair for %d".into(),
        refusal: "Undamaged".into(),
        insufficient: String::new(),
        portrait: None,
        repair: Some(Repair {
            retail: 120,
            haggle: 40,
            training: 2,
            effectiveness: 48,
            broken: "Broken".into(),
        }),
    };
    let id = Session::default().state.generated_id();
    let mut item = crate::content::inventory::tests::fixture_item(id, 6053, 5);
    item.inventory_art = Some(0x6000_0000);
    item.stats.worth = 1000;
    item.stats.hp = [110, -10, 25];
    // Retail and Haggle give 651, then condition gives 488. A quarter
    // of half that value is 61. The merchant's available gold is irrelevant.
    assert_eq!(service.offer(&item), "Repair for 61");
    item.stats.hp[2] = 100;
    assert_eq!(service.price(&item), Ok(2));
    item.stats.hp[2] = 0;
    assert_eq!(service.price(&item), Err("Undamaged"));
    item.set_broken();
    assert_eq!(service.price(&item), Err("Broken"));
    service.repair.as_mut().unwrap().training = 3;
    assert_eq!(service.price(&item), Ok(325));
    item.apply_repair(item.repair_points(80), 3, false);
    assert!(!item.broken());
    assert_eq!(item.stats.hp, [110, -15, 0]);
    assert_eq!(service.price(&item), Err("Undamaged"));
    item.stats.hp = [0, 0, 1];
    assert!(service.price(&item).is_err());
}

fn open(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    r.talk_to_actor(w, DEALER).unwrap();
    let c = w.conversation().unwrap();
    assert_eq!((c.script_id(), c.turn.line), (1994, 21));
    let row = c.turn.responses.iter().find(|r| r.id == Some(24)).unwrap();
    assert_eq!(row.item_service(), Some(ItemService::Repair));
    assert!(row.available);
    reply(r, w, 24);
    assert_eq!(
        w.item_service(),
        Some(ItemService::Repair),
        "{}",
        w.dialogue_diagnostic()
    );
    assert!(w.conversation().is_none());
}

fn repair(w: &mut InteractiveWorld, r: &mut InventoryReader, key: &str) -> Result<(), String> {
    r.pay_for_item_service(w, key, ItemService::Repair)
}

#[test]
#[ignore = "requires installed Tarant and the norepairmerchant save"]
fn installed_m173_paid_repair() {
    let mut s = save::Store::user().unwrap().load(DOCKS).unwrap();
    let (mut w, mut r) = tulla::restore(&s);
    let clock = Clock::from_save(s.clock);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    let cash = w.inventory_counters()[0];
    let purse = w.npc_gold(r.resources(), DEALER).unwrap();
    let pack = parse_id(PACK).unwrap();
    let worn = parse_id(WORN).unwrap();
    open(&mut w, &mut r);
    assert!(repair(&mut w, &mut r, PACK).is_err());
    assert!(r.finish_trade(&mut w));
    assert!(w.conversation().is_none() && !w.in_dialogue_inventory());
    assert_eq!(w.inventory_counters()[0], cash);

    // Both items start undamaged in the original slot.
    let changes = &mut w.cache.inventory.state.changes;
    assert_eq!(changes[&pack].place, Place::Owned(Owner::Player));
    assert_eq!(changes[&worn].place, Place::Equipped(EquipmentSlot::Boots));
    for (id, damage) in [(pack, 90), (worn, 70)] {
        let change = changes.get_mut(&id).unwrap();
        assert_eq!(change.item.stats.hp[2], 0);
        change.item.stats.hp[2] = damage;
    }
    if std::env::var("ARCANUM_M173_EXPORT").as_deref() == Ok("1") {
        s.objects = w.save_objects();
        write_playtest(&s, "M173 - Docks repairs", None);
    }
    open(&mut w, &mut r);
    let service = w.item_service.as_ref().unwrap();
    let terms = service.repair.as_ref().unwrap();
    assert_eq!((terms.training, terms.effectiveness), (2, 48));
    let contents = r.contents(&w, None).unwrap();
    let (price, equipped_price) = (23u32, 47u32);
    for (id, cost, condition) in [(PACK, price, "210/300"), (WORN, equipped_price, "50/120")] {
        let entry = contents
            .entries
            .iter()
            .chain(&contents.equipment)
            .find(|e| e.id == id)
            .unwrap();
        assert_eq!(entry.examination.condition, condition);
        let offer = entry.service_offer.as_deref().unwrap();
        assert!(offer.contains(&cost.to_string()));
        let report = w.inspect_item_owner(r.resources(), id).unwrap();
        assert_eq!(report["service_offer"], offer);
        assert_eq!(report["service_price"], cost);
    }
    assert!(r.finish_trade(&mut w));
    assert!(repair(&mut w, &mut r, PACK).is_err());
    assert_eq!(w.inventory_counters()[0], cash);
    assert_eq!(w.cache.inventory.state.changes[&pack].item.stats.hp[2], 90);
    open(&mut w, &mut r);
    assert!(r.identify_item(&mut w, PACK).is_err());
    w.adjust_player_gold(r.resources(), i64::from(price) - 1 - cash as i64)
        .unwrap();
    assert!(repair(&mut w, &mut r, PACK).is_err());
    assert_eq!(w.inventory_counters()[0], u64::from(price) - 1);
    assert_eq!(w.npc_gold(r.resources(), DEALER).unwrap(), purse);
    assert_eq!(w.cache.inventory.state.changes[&pack].item.stats.hp[2], 90);
    w.adjust_player_gold(r.resources(), cash as i64 - i64::from(price) + 1)
        .unwrap();
    // If the merchant can't receive the payment, roll back the debit too.
    let room = i64::from(i32::MAX) - i64::from(purse);
    w.adjust_npc_gold(r.resources(), DEALER, room).unwrap();
    assert!(repair(&mut w, &mut r, PACK).is_err());
    assert_eq!(w.inventory_counters()[0], cash);
    assert_eq!(w.cache.inventory.state.changes[&pack].item.stats.hp[2], 90);
    w.adjust_npc_gold(r.resources(), DEALER, -room).unwrap();
    repair(&mut w, &mut r, PACK).unwrap();
    assert!(w.inspect_item_owner(r.resources(), PACK).unwrap()["service_price"].is_null());
    assert!(repair(&mut w, &mut r, PACK).is_err());
    repair(&mut w, &mut r, WORN).unwrap();
    assert!(r.finish_trade(&mut w));
    let check = |w: &InteractiveWorld, r: &mut InventoryReader| {
        let changes = &w.cache.inventory.state.changes;
        assert_eq!(changes[&pack].item.stats.hp, [300, -3, 0]);
        assert_eq!(changes[&worn].item.stats.hp, [120, -1, 13]);
        assert_eq!(changes[&pack].place, Place::Owned(Owner::Player));
        assert_eq!(changes[&worn].place, Place::Equipped(EquipmentSlot::Boots));
        assert_eq!(
            w.inventory_counters()[0],
            cash - u64::from(price + equipped_price)
        );
        assert_eq!(
            w.npc_gold(r.resources(), DEALER).unwrap(),
            purse + price + equipped_price
        );
    };
    check(&w, &mut r);
    let temp = save::Store::temporary();
    save_at(&w, &mut s, &temp, "Paid repair");
    drop((w, r));
    let (w, mut r) = tulla::restore(&temp.load("auto").unwrap());
    check(&w, &mut r);
    std::fs::remove_dir_all(temp.directory()).unwrap();
}
