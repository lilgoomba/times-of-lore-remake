//! Items: what lies in the world, what the player carries, gold, food,
//! the thrown dagger and axe, and what each item does when used. The
//! rules follow `AM-GAME` (docs/items.md); the item names, placements
//! and icons come from the player's own files at runtime.

use tol_amiga::objects::{ItemInit, OWNER_DROPPED, OWNER_MAP, OWNER_PLAYER, OWNER_POOL};

/// Item types (`$B864` order).
pub const GREEN_POTION: u8 = 0;
pub const BROWN_POTION: u8 = 1;
pub const WHITE_POTION: u8 = 2;
pub const GREEN_SCROLL: u8 = 3;
pub const BROWN_SCROLL: u8 = 4;
pub const WHITE_SCROLL: u8 = 5;
pub const DAGGER: u8 = 6;
pub const AXE: u8 = 14;
pub const BOOTS: u8 = 22;
pub const GOLD: u8 = 23;
pub const FOOD: u8 = 24;
pub const HOLY_WATER: u8 = 25;
pub const WHITE_KEY: u8 = 26;
pub const RING: u8 = 28;
/// The stone tablet (`$9FCC` describes it apart).
pub const TABLET: u8 = 0x1D;
pub const SPHERE: u8 = 31;
pub const CHIME: u8 = 33;
/// Door lock value that no key opens: the barred door, unbarred by
/// ringing the Chime (`$1120A`).
pub const CHIME_LOCK: u8 = CHIME;
/// How many items the player can carry (`$A3E0`: "You have too much already!").
pub const PACK_SIZE: usize = 10;
/// Take reach: item centre within 31 pixels of the player's centre (`$B532`).
pub const TAKE_REACH: i64 = 31;
/// Tiles a thrown weapon flies (`$5CAE`).
pub const THROW_TILES: u32 = 11;

/// The eight rotation frames of the dagger (6-13) and axe (14-21) are
/// one item each.
pub fn base_type(ty: u8) -> u8 {
    match ty {
        6..=13 => DAGGER,
        14..=21 => AXE,
        t => t,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub ty: u8,
    pub x: i16,
    pub y: i16,
    pub layer: i16,
    /// Building slot, -1 = outdoors / any.
    pub building: i16,
    pub owner: i16,
}

impl From<ItemInit> for Slot {
    fn from(i: ItemInit) -> Slot {
        Slot {
            ty: i.ty,
            x: i.x,
            y: i.y,
            layer: i.layer,
            building: i.building,
            owner: i.owner,
        }
    }
}

impl Slot {
    pub fn on_ground(&self) -> bool {
        self.x >= 0 && (self.owner == OWNER_MAP || self.owner == OWNER_DROPPED)
    }
    /// Where the item is drawn: building -1 shows anywhere, otherwise
    /// building and layer must match the view (`$D1E` list).
    pub fn visible_in(&self, building: i16, layer: i16) -> bool {
        self.on_ground()
            && (self.building == -1 || (self.building == building && self.layer == layer))
    }
    fn centre(&self) -> (i64, i64) {
        (self.x as i64 * 8 + 4, self.y as i64 * 8 + 4)
    }
}

/// A dagger or axe in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thrown {
    pub slot: usize,
    pub x: i64,
    pub y: i64,
    pub dx: i64,
    pub dy: i64,
    pub steps: u32,
    /// The axe on its way back.
    pub returning: bool,
}

/// The player's items and the world's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Items {
    pub slots: Vec<Slot>,
    /// Carried item slots in the order taken.
    pub pack: Vec<usize>,
    pub gold: u16,
    pub food: u16,
    /// Magic boots worn (`$1122E`): the player moves twice per frame.
    pub boots: bool,
    /// Green Scroll travels left (`$11230`) and Brown Potion dashes left
    /// (`$11232`).
    pub scroll_charges: u8,
    pub potion_charges: u8,
    pub thrown: Option<Thrown>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Taken {
    Item(u8),
    Gold(u16),
    Food,
    TooMuch,
}

/// What using an item does; the game carries it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Health to this value (Green Potion: 99).
    HealTo(i32),
    /// Health up by this much (White Potion: 24-39).
    Heal(i32),
    /// Brown Potion: dash in the facing direction until blocked.
    Dash,
    /// Green Scroll: choose a town to travel to.
    Travel,
    /// Brown Scroll: every monster dies.
    KillAll,
    /// White Scroll: monsters freeze for this many updates.
    Freeze(u32),
    /// Ring: monsters wander for this many updates.
    Calm(u32),
    BootsOn,
    /// Holy Water / Sphere: destroys the person in this object slot if
    /// they are near (the Lyche, the Grey Abbot).
    Banish(usize),
    /// Chime: the barred door opens.
    Chime,
    /// Nothing happens ("You can't use that here").
    Nothing,
}

impl Items {
    pub fn new(init: &[ItemInit]) -> Items {
        Items {
            slots: init.iter().map(|&i| Slot::from(i)).collect(),
            pack: Vec::new(),
            gold: 0,
            food: 0,
            boots: false,
            scroll_charges: 3,
            potion_charges: 3,
            thrown: None,
        }
    }

    /// Carried item types.
    pub fn held(&self) -> Vec<u8> {
        self.pack
            .iter()
            .map(|&s| base_type(self.slots[s].ty))
            .collect()
    }

    pub fn has(&self, ty: u8) -> bool {
        self.held().contains(&base_type(ty))
    }

    fn find_held(&self, ty: u8) -> Option<usize> {
        self.pack
            .iter()
            .copied()
            .find(|&s| base_type(self.slots[s].ty) == base_type(ty))
    }

    /// Items on the ground the player can reach from centre pixel (px,
    /// py) in the given view; the axe is skipped while one is carried.
    pub fn reachable(&self, px: i64, py: i64, building: i16, layer: i16) -> Vec<usize> {
        let axe = self.has(AXE);
        (0..self.slots.len())
            .filter(|&i| {
                let s = self.slots[i];
                let (cx, cy) = s.centre();
                s.visible_in(building, layer)
                    && (cx - px).abs() <= TAKE_REACH
                    && (cy - py).abs() <= TAKE_REACH
                    && !(axe && base_type(s.ty) == AXE)
            })
            .collect()
    }

    /// Take (`$A3E0`). `rand` is a random number (gold: 4 + rand & 7).
    pub fn take(&mut self, slot: usize, rand: u16) -> Taken {
        let ty = self.slots[slot].ty;
        match ty {
            GOLD => {
                let g = 4 + (rand & 7);
                self.gold = self.gold.saturating_add(g);
                self.return_to_pool(slot);
                Taken::Gold(g)
            }
            FOOD => {
                self.food = self.food.saturating_add(1);
                self.return_to_pool(slot);
                Taken::Food
            }
            _ if self.pack.len() >= PACK_SIZE => Taken::TooMuch,
            _ => {
                let s = &mut self.slots[slot];
                s.owner = OWNER_PLAYER;
                s.x = -1;
                if base_type(ty) != ty {
                    s.ty = base_type(ty);
                }
                self.pack.push(slot);
                Taken::Item(base_type(ty))
            }
        }
    }

    fn return_to_pool(&mut self, slot: usize) {
        let s = &mut self.slots[slot];
        s.owner = OWNER_POOL;
        s.x = -1;
        self.pack.retain(|&p| p != slot);
    }

    /// Removes a carried item from the pack (used up or given away).
    pub fn remove(&mut self, slot: usize) {
        if self.slots[slot].ty == BOOTS {
            self.boots = false;
        }
        self.return_to_pool(slot);
    }

    /// Drop (`$A2D8`) at tile (x, y) of the view; dropping the boots
    /// takes them off.
    pub fn drop_at(&mut self, slot: usize, x: i64, y: i64, building: i16, layer: i16) {
        if self.slots[slot].ty == BOOTS {
            self.boots = false;
        }
        self.pack.retain(|&p| p != slot);
        let s = &mut self.slots[slot];
        s.owner = OWNER_MAP;
        s.x = x as i16;
        s.y = y as i16;
        s.building = building;
        s.layer = layer;
    }

    /// Give a carried item to person `npc` (it leaves the pack).
    pub fn give(&mut self, slot: usize, npc: usize) {
        if self.slots[slot].ty == BOOTS {
            self.boots = false;
        }
        self.pack.retain(|&p| p != slot);
        let s = &mut self.slots[slot];
        s.owner = npc as i16;
        s.x = -1;
    }

    /// A person gives or sells an item: the first slot of that type
    /// wherever it is (`$AEFA`) joins the pack.
    pub fn receive(&mut self, ty: u8) -> bool {
        if self.pack.len() >= PACK_SIZE || self.has(ty) && ty != FOOD {
            return false;
        }
        let Some(slot) =
            (0..self.slots.len()).find(|&i| base_type(self.slots[i].ty) == base_type(ty))
        else {
            return false;
        };
        let s = &mut self.slots[slot];
        s.owner = OWNER_PLAYER;
        s.x = -1;
        s.ty = base_type(ty);
        self.pack.push(slot);
        true
    }

    /// A monster's drop (`$41DC`): a spare pool item appears at tile
    /// (x+1, y+1), outdoors. Returns its type.
    pub fn drop_from_monster(&mut self, x: i64, y: i64, rand: u16) -> Option<u8> {
        let pool: Vec<usize> = (0..self.slots.len())
            .filter(|&i| self.slots[i].owner == OWNER_POOL)
            .collect();
        if pool.is_empty() {
            return None;
        }
        let slot = pool[rand as usize % pool.len()];
        let s = &mut self.slots[slot];
        s.owner = OWNER_DROPPED;
        s.x = (x + 1) as i16;
        s.y = (y + 1) as i16;
        s.layer = 3;
        s.building = -1;
        Some(s.ty)
    }

    /// Use (`$9C70`): the effect of a carried item; used-up items leave
    /// the pack. `rand` is a random number.
    pub fn use_item(&mut self, slot: usize, rand: u16) -> Effect {
        let ty = base_type(self.slots[slot].ty);
        let e = match ty {
            GREEN_POTION => Effect::HealTo(99),
            WHITE_POTION => Effect::Heal(24 + (rand & 15) as i32),
            BROWN_POTION => {
                if self.potion_charges == 0 {
                    return Effect::Nothing;
                }
                self.potion_charges -= 1;
                if self.potion_charges == 0 {
                    self.remove(slot);
                }
                return Effect::Dash;
            }
            GREEN_SCROLL => {
                if self.scroll_charges == 0 {
                    return Effect::Nothing;
                }
                self.scroll_charges -= 1;
                if self.scroll_charges == 0 {
                    self.remove(slot);
                }
                return Effect::Travel;
            }
            BROWN_SCROLL => Effect::KillAll,
            WHITE_SCROLL => Effect::Freeze(100 + (rand & 63) as u32),
            RING => Effect::Calm(100),
            BOOTS => {
                self.boots = true;
                return Effect::BootsOn;
            }
            HOLY_WATER => return Effect::Banish(0x34),
            SPHERE => return Effect::Banish(0x36),
            CHIME => return Effect::Chime,
            _ => return Effect::Nothing,
        };
        self.remove(slot);
        e
    }

    /// Throws the carried dagger or axe from tile (x, y) in direction
    /// (dx, dy). Returns false if neither is carried.
    pub fn throw(&mut self, x: i64, y: i64, dx: i64, dy: i64) -> bool {
        if self.thrown.is_some() {
            return false;
        }
        let Some(slot) = self.find_held(AXE).or_else(|| self.find_held(DAGGER)) else {
            return false;
        };
        self.pack.retain(|&p| p != slot);
        self.slots[slot].owner = OWNER_MAP;
        self.slots[slot].x = -1;
        self.thrown = Some(Thrown {
            slot,
            x,
            y,
            dx,
            dy,
            steps: 0,
            returning: false,
        });
        true
    }
}

/// What the thrown weapon did this step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flight {
    Flying,
    /// Landed on the ground (Classic dagger).
    Landed,
    /// Back in the pack.
    Returned,
    /// The axe stuck in a tree (Classic).
    Stuck,
}

/// Rules for the thrown weapons (NES QoL items 5 and 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrowRules {
    pub dagger_returns: bool,
    pub axe_never_sticks: bool,
}

impl Items {
    /// One step (1 tile) of the thrown weapon. `blocked(tx, ty)` returns
    /// the attribute class: 0 open, 1 tree/wall. `hit` is called with
    /// each tile; returns whether a monster was struck. `player` is the
    /// player's centre tile.
    pub fn step_thrown(
        &mut self,
        rules: ThrowRules,
        player: (i64, i64),
        building: i16,
        layer: i16,
        blocked: impl Fn(i64, i64) -> bool,
        mut hit: impl FnMut(i64, i64) -> bool,
    ) -> Flight {
        let Some(mut t) = self.thrown else {
            return Flight::Flying;
        };
        let axe = base_type(self.slots[t.slot].ty) == AXE;
        if t.returning {
            // The axe homes in on the player.
            t.x += (player.0 - t.x).signum();
            t.y += (player.1 - t.y).signum();
            if (t.x - player.0).abs() <= 1 && (t.y - player.1).abs() <= 1 {
                return self.catch(t.slot);
            }
            self.thrown = Some(t);
            return Flight::Flying;
        }
        let (nx, ny) = (t.x + t.dx, t.y + t.dy);
        let wall = blocked(nx, ny);
        let struck = !wall && hit(nx, ny);
        t.steps += 1;
        if wall && axe && !rules.axe_never_sticks {
            self.land(t.slot, t.x, t.y, building, layer);
            return Flight::Stuck;
        }
        if !wall {
            t.x = nx;
            t.y = ny;
        }
        if wall || struck || t.steps >= THROW_TILES {
            if axe {
                t.returning = true;
                self.thrown = Some(t);
                return Flight::Flying;
            }
            if rules.dagger_returns {
                return self.catch(t.slot);
            }
            self.land(t.slot, t.x, t.y, building, layer);
            return Flight::Landed;
        }
        self.thrown = Some(t);
        Flight::Flying
    }

    fn catch(&mut self, slot: usize) -> Flight {
        self.thrown = None;
        let s = &mut self.slots[slot];
        s.owner = OWNER_PLAYER;
        s.x = -1;
        self.pack.push(slot);
        Flight::Returned
    }

    fn land(&mut self, slot: usize, x: i64, y: i64, building: i16, layer: i16) {
        self.thrown = None;
        let s = &mut self.slots[slot];
        s.owner = OWNER_MAP;
        s.x = x as i16;
        s.y = y as i16;
        s.building = building;
        s.layer = layer;
    }

    /// Lodging: Classic rules take the boots off for the night (NES QoL
    /// item 6 keeps them on; the Amiga code keeps them too, see
    /// docs/items.md).
    pub fn sleep(&mut self, boots_stay_on: bool) -> bool {
        let was = self.boots;
        if !boots_stay_on {
            self.boots = false;
        }
        was && !self.boots
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn init() -> Vec<ItemInit> {
        let it = |ty, x, y, owner| ItemInit {
            ty,
            x,
            y,
            layer: 3,
            building: -1,
            owner,
        };
        vec![
            it(DAGGER, 100, 100, -1),
            it(AXE + 3, 102, 100, -1),
            it(GOLD, 101, 101, -1),
            it(FOOD, 99, 101, -1),
            it(BOOTS, 300, 300, -1),
            it(GREEN_POTION, -1, -1, OWNER_POOL),
        ]
    }

    #[test]
    fn take_reach_and_kinds() {
        let mut it = Items::new(&init());
        let near = it.reachable(100 * 8 + 4, 100 * 8 + 4, -1, 3);
        assert_eq!(near, vec![0, 1, 2, 3]);
        assert_eq!(it.take(0, 0), Taken::Item(DAGGER));
        assert_eq!(it.take(1, 0), Taken::Item(AXE), "axe frames are one item");
        assert_eq!(it.take(2, 5), Taken::Gold(9));
        assert_eq!(it.take(3, 0), Taken::Food);
        assert_eq!((it.gold, it.food), (9, 1));
        assert_eq!(it.held(), vec![DAGGER, AXE]);
        assert!(it.reachable(804, 804, -1, 3).is_empty());
        // Gold and food went back to the pool for monster drops.
        assert_eq!(it.slots[2].owner, OWNER_POOL);
    }

    #[test]
    fn pack_is_limited() {
        let mut v = init();
        for _ in 0..12 {
            v.push(ItemInit {
                ty: RING,
                x: 100,
                y: 100,
                layer: 3,
                building: -1,
                owner: -1,
            });
        }
        let mut it = Items::new(&v);
        let mut last = Taken::Food;
        for s in 6..v.len() {
            last = it.take(s, 0);
        }
        assert_eq!(last, Taken::TooMuch);
        assert_eq!(it.pack.len(), PACK_SIZE);
    }

    #[test]
    fn drop_and_boots() {
        let mut it = Items::new(&init());
        it.take(4, 0);
        assert_eq!(it.use_item(4, 0), Effect::BootsOn);
        assert!(it.boots);
        it.drop_at(4, 10, 11, 5, 2);
        assert!(!it.boots, "dropping the boots takes them off");
        assert!(it.slots[4].visible_in(5, 2));
        assert!(!it.slots[4].visible_in(5, 1));
    }

    #[test]
    fn boots_and_sleep() {
        let mut it = Items::new(&init());
        it.boots = true;
        assert!(!it.sleep(true));
        assert!(it.boots, "Remastered: boots stay on");
        assert!(it.sleep(false));
        assert!(!it.boots, "Classic: boots come off at the inn");
    }

    #[test]
    fn potions_are_used_up() {
        let mut it = Items::new(&init());
        assert!(it.receive(GREEN_POTION));
        let s = it.pack[0];
        assert_eq!(it.use_item(s, 0), Effect::HealTo(99));
        assert!(it.pack.is_empty());
    }

    #[test]
    fn monster_drop_uses_the_pool() {
        let mut it = Items::new(&init());
        assert_eq!(it.drop_from_monster(50, 60, 0), Some(GREEN_POTION));
        assert_eq!((it.slots[5].x, it.slots[5].y), (51, 61));
        assert_eq!(it.drop_from_monster(50, 60, 0), None);
    }

    fn fly(it: &mut Items, rules: ThrowRules, wall_x: i64) -> Flight {
        for _ in 0..40 {
            let f = it.step_thrown(rules, (100, 100), -1, 3, |x, _| x >= wall_x, |_, _| false);
            if f != Flight::Flying {
                return f;
            }
        }
        Flight::Flying
    }

    #[test]
    fn dagger_lands_or_returns() {
        let classic = ThrowRules {
            dagger_returns: false,
            axe_never_sticks: false,
        };
        let remastered = ThrowRules {
            dagger_returns: true,
            axe_never_sticks: true,
        };
        let mut it = Items::new(&init());
        it.take(0, 0);
        assert!(it.throw(100, 100, 1, 0));
        assert!(it.held().is_empty());
        assert_eq!(fly(&mut it, classic, 1000), Flight::Landed);
        assert_eq!(it.slots[0].x, 100 + THROW_TILES as i16);
        let mut it = Items::new(&init());
        it.take(0, 0);
        it.throw(100, 100, 1, 0);
        assert_eq!(fly(&mut it, remastered, 1000), Flight::Returned);
        assert_eq!(it.held(), vec![DAGGER]);
    }

    #[test]
    fn axe_sticks_or_comes_back() {
        let classic = ThrowRules {
            dagger_returns: false,
            axe_never_sticks: false,
        };
        let remastered = ThrowRules {
            dagger_returns: true,
            axe_never_sticks: true,
        };
        let mut it = Items::new(&init());
        it.take(1, 0);
        it.throw(100, 100, 1, 0);
        assert_eq!(fly(&mut it, classic, 105), Flight::Stuck);
        assert_eq!(it.slots[1].x, 104);
        let mut it = Items::new(&init());
        it.take(1, 0);
        it.throw(100, 100, 1, 0);
        assert_eq!(fly(&mut it, remastered, 105), Flight::Returned);
        // In the open the axe always flies back.
        let mut it = Items::new(&init());
        it.take(1, 0);
        it.throw(100, 100, 1, 0);
        assert_eq!(fly(&mut it, classic, 1000), Flight::Returned);
    }
}
