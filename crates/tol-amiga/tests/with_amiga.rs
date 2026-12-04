//! Checks that need the user's own Amiga files. Set `TOL_AMIGA` to the
//! disk image or the folder with the game files; without it these tests
//! skip themselves (CI has no game files).

use tol_amiga::bytekiller::decompress;
use tol_amiga::graphics::sprite_cell_count;
use tol_amiga::maps::{tile_attributes, world_tile_index, ATTR_SOLID, WORLD_PLAYABLE_HEIGHT};
use tol_amiga::source::AmigaSource;

fn source() -> Option<AmigaSource> {
    let Some(p) = std::env::var_os("TOL_AMIGA") else {
        eprintln!("skipped: TOL_AMIGA is not set");
        return None;
    };
    Some(AmigaSource::open(std::path::Path::new(&p)).expect("open TOL_AMIGA"))
}

fn alldata(src: &AmigaSource) -> Vec<u8> {
    decompress(src.read("ALLDATA.CRN").expect("ALLDATA.CRN")).expect("decompress")
}

#[test]
fn tile_attributes_mark_solid_tiles() {
    let Some(src) = source() else { return };
    let d = alldata(&src);
    let attr = tile_attributes(&d).unwrap();
    let solid = attr.iter().filter(|&&a| a & ATTR_SOLID != 0).count();
    assert!((20..200).contains(&solid), "{solid} solid tiles");
    assert_ne!(attr[0x7F] & ATTR_SOLID, 0, "filler tile is solid");
}

#[test]
fn world_has_open_ground_and_obstacles() {
    let Some(src) = source() else { return };
    let d = alldata(&src);
    let attr = tile_attributes(&d).unwrap();
    let (mut open, mut blocked) = (0usize, 0usize);
    for ty in (0..WORLD_PLAYABLE_HEIGHT).step_by(7) {
        for tx in (0..2048).step_by(7) {
            let t = world_tile_index(&d, tx, ty).unwrap();
            if attr[t as usize] & ATTR_SOLID == 0 {
                open += 1;
            } else {
                blocked += 1;
            }
        }
    }
    assert!(
        open > 10_000 && blocked > 10_000,
        "{open} open, {blocked} blocked"
    );
}

#[test]
fn player_sprites_have_20_cells() {
    let Some(src) = source() else { return };
    for n in 0..3 {
        let d = decompress(src.read(&format!("CHARACT{n}.ST")).unwrap()).unwrap();
        assert_eq!(sprite_cell_count(&d), 20);
    }
}

#[test]
fn building_placements_from_am_game() {
    let Some(src) = source() else { return };
    let prog = decompress(src.read("AM-GAME").expect("AM-GAME")).expect("decompress AM-GAME");
    let p = tol_amiga::program::Placements::from_program(&prog).unwrap();
    assert_eq!(p.list.len(), 44, "{:?}", p.list);
    assert!(p.list.iter().all(|q| q.piece < 13));
    // Pieces 0 and 7 have a key, most have none.
    assert!(p.lock_item.iter().filter(|l| l.is_none()).count() >= 10);
    assert!(p.entry_layer.iter().all(|&l| (1..=2).contains(&l)));
    // Every placement covers the filler pattern of the world map.
    let d = alldata(&src);
    let q = p.list[0];
    let t = world_tile_index(&d, q.x, q.y).unwrap();
    assert_eq!(t, world_tile_index(&d, q.x + 4, q.y + 4).unwrap());
}
