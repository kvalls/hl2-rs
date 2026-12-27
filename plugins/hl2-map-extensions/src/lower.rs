//! Lowers a building tree (`layout`) to the world-space plan the builders use (`plan`), checking
//! it against the descriptor catalog on the way. Every derived fact is worked out here once:
//! the style each surface inherits, the wall each facade opening goes through, the world
//! position of everything placed relative to a room. Errors name the path of what is wrong
//! (`station_west/ground/hall/wall_max_x/openings/0`).

mod rounds;
use crate::Catalog;
use crate::contents::{self, Contents};
use crate::format::Motion;
use crate::geometry::{Facing, Rect};
use crate::layout::{self, SIDES, Style, WallOpening};
use crate::plan::{self, Choices, InteriorDoor, Panels, PlacedLink, PlacedOpening, RoomFixture};
use crate::steps::Flight;
use crate::wall::Front;
use crate::wall::sides::{Filling, Line, Wall};
use glam::Vec2;

/// Rooms facing each other across at most this gap can be joined by an opening.
pub(crate) const MAX_GAP: f32 = 32.;
/// The thickest wall a facade's opening goes through to its room.
const MAX_WALL: f32 = 64.;

/// Lowers building `n` of a map file's.
pub fn building(
    all: &[layout::Building],
    n: usize,
    catalog: &Catalog,
) -> Result<plan::Building, String> {
    let b = &all[n];
    if b.pose.is_some() && b.facades.iter().any(|f| f.repaint.is_some()) {
        return Err(format!(
            "{}: repaint needs an axis-aligned map facade",
            b.id
        ));
    }
    let b = &behind_facades(b)?;
    let kit = catalog
        .room(&b.kit)
        .ok_or(format!("{}: unknown room kit {}", b.id, b.kit))?;
    let base = Style {
        walls: Some(kit.walls.clone()),
        floor: Some(kit.floor.clone()),
        ceiling: Some(kit.ceiling.clone()),
        thickness: None,
    };
    let style = b.style.over(&base);
    let facades = b
        .facades
        .iter()
        .map(|f| facade(f, (b, &all[..n], &all[n..]), catalog));
    let facades = facades.collect::<Result<Vec<_>, _>>()?;
    let mut storeys: Vec<plan::Storey> = Vec::new();
    for (s, st) in b.storeys.iter().enumerate() {
        let path = format!(
            "{}/{}",
            b.id,
            st.id.clone().unwrap_or_else(|| s.to_string())
        );
        let below = storeys.last().map_or(f32::NEG_INFINITY, |p| p.ceiling);
        if st.z[0] <= below || st.z[1] <= st.z[0] {
            return Err(format!("{path}: storey heights out of order"));
        }
        let style = st.style.over(&style);
        let mut lowered = plan::Storey {
            path: path.clone(),
            floor: st.z[0],
            ceiling: st.z[1],
            rooms: Vec::new(),
            doors: Vec::new(),
            links: Vec::new(),
        };
        for room in &st.rooms {
            let path = format!("{path}/{}", room.id);
            let site = Site {
                storey: st,
                above: b.storeys.get(s + 1),
                path: &path,
            };
            let room = lower_room(room, &style, site, catalog, &mut lowered)?;
            lowered.rooms.push(room);
        }
        check_doors_once(&lowered, &path)?;
        storeys.push(lowered);
    }
    crate::slide::check(b, catalog)?;
    Ok(plan::Building {
        id: b.id.clone(),
        kit: b.kit.clone(),
        facades,
        storeys,
    })
}

/// The building with every room that a facade opens into moved up to the back of that wall. One
/// with an outline has its place already, and one that is not behind it stays where it is, for
/// `leads_to` to refuse.
fn behind_facades(b: &layout::Building) -> Result<layout::Building, String> {
    let mut b = b.clone();
    for f in &b.facades {
        let path = format!("{}/facades/{}", b.id, f.id);
        if !(f.thickness > 0. && f.thickness <= MAX_WALL) {
            let thick = f.thickness;
            return Err(format!(
                "{path}: thickness {thick}: over 0, up to {MAX_WALL}"
            ));
        }
        let out = street(f).map_err(|e| format!("{path}: {e}"))?.facing;
        let back = f.corner[out.axis] - out.sign * f.thickness;
        let rooms = b.storeys.iter_mut().flat_map(|s| &mut s.rooms);
        let opened = |room: &&mut layout::Room| {
            let mut openings = f.openings.iter();
            openings.any(|o| o.to.as_ref() == Some(&room.id))
        };
        for room in rooms.filter(opened).filter(|r| r.outline.is_empty()) {
            let side = match out.sign > 0. {
                true => &mut room.max[out.axis],
                false => &mut room.min[out.axis],
            };
            let behind = (f.corner[out.axis] - *side) * out.sign;
            if (0. ..=MAX_WALL).contains(&behind) {
                *side = back;
            }
        }
    }
    Ok(b)
}

/// A facade in world terms: its area, its face, and each opening against the room behind it.
fn facade(
    f: &layout::Facade,
    (building, before, after): (&layout::Building, &[layout::Building], &[layout::Building]),
    catalog: &Catalog,
) -> Result<plan::Facade, String> {
    let path = format!("{}/facades/{}", building.id, f.id);
    let error = |e: String| format!("{path}: {e}");
    let seen = street(f).map_err(error)?;
    let repaint = match &f.repaint {
        Some(r) if catalog.panel(&r.panel).is_none() => {
            return Err(error(format!("unknown panel {}", r.panel)));
        }
        Some(r) if !(0. ..f.height).contains(&r.y) => {
            return Err(error(format!("repaint y {} is not on it", r.y)));
        }
        Some(r) => {
            catalog.finishes(&r.panel).map_err(error)?;
            let size = Vec2::new(f.width, f.height - r.y);
            Some((r.panel.clone(), seen.rect([0., r.y], size)))
        }
        None => None,
    };
    let face = f.corner[seen.facing.axis];
    let front = match &f.profile_of {
        None => seen.line(face, &f.profile).map(|line| (line, None)),
        Some(_) if !f.profile.is_empty() => Err("it has a profile and a profile_of".to_owned()),
        Some(room) => rounds::seen_from(room, seen.facing, (building, before, after))
            .map(|(line, reach)| (line, Some(reach))),
    };
    let (front, reach) = front.map_err(error)?;
    // The corner of a facade that is a room's wall may be off it: its face is where that wall
    // comes furthest out at an opening.
    let face_at = |rect: Rect| match reach {
        Some(_) => front.furthest((rect.min.x, rect.max.x), seen.facing.sign),
        None => face,
    };
    let area = seen.rect([0.; 2], Vec2::new(f.width, f.height));
    let mut faces = Vec::new();
    let mut inner = None;
    let (mut placed, mut stairs) = (Vec::new(), Vec::new());
    for (n, opening) in f.openings.iter().enumerate() {
        let error = |e: String| format!("{path}/openings/{n}: {e}");
        let kit = contents::of(opening, catalog, seen.facing.right()).map_err(error)?;
        let rect = fitted(opening, &kit, seen, [f.width, f.height]).map_err(error)?;
        let to = opening.to.as_deref();
        let to = to.ok_or_else(|| error("it needs `to`, the room behind it".to_owned()))?;
        let face = face_at(rect);
        faces.push(face * seen.facing.sign);
        if let Some(reach) = reach {
            rounds::within(rect, reach, f.profile_of.as_deref().unwrap_or("")).map_err(error)?;
        }
        let (plane, [back, all]) =
            leads_to(to, (seen.facing, face), rect, building).map_err(error)?;
        if inner.is_some_and(|i: f32| (i - plane).abs() > 0.5) {
            return Err(error(format!(
                "the wall of {to} is not in line with the other rooms'; list it on a facade of its own"
            )));
        }
        let wall = Wall {
            facing: seen.facing,
            front: front.clone(),
            back,
        };
        let whole = Wall {
            back: all,
            ..wall.clone()
        };
        let slot = slot((kit, rect), opening, (wall, face)).map_err(error)?;
        slides_inside(&slot, &whole).map_err(error)?;
        placed.push(PlacedOpening {
            to: Some(to.to_owned()),
            ..slot
        });
        inner = Some(plane);
        let flight = flight(opening, (seen.facing, face, rect), (f, &front, area));
        stairs.extend(flight.map_err(error)?);
    }
    let face = match faces.into_iter().reduce(f32::max) {
        Some(furthest) => furthest * seen.facing.sign,
        None => face_at(area),
    };
    let inner = inner.unwrap_or(face);
    let wall = Wall {
        facing: seen.facing,
        front,
        back: Line::flat(inner),
    };
    Ok(plan::Facade {
        id: f.id.clone(),
        path,
        facing: seen.facing,
        face,
        inner,
        wall,
        area,
        repaint,
        placed,
        stairs,
    })
}

/// The stairs up to an opening over `rect` of a facade, whose face there is the plane at `face`.
fn flight(
    opening: &WallOpening,
    (facing, face, rect): (Facing, f32, Rect),
    (f, front, area): (&layout::Facade, &Line, Rect),
) -> Result<Option<Flight>, String> {
    let Some(stairs) = &opening.stairs else {
        return Ok(None);
    };
    let flight = Flight::new(stairs, rect, (facing, face), f.corner[2])?;
    flight.against(front, (area.min.x, area.max.x)).map(Some)
}

/// A facade's wall as seen from the street.
pub(crate) fn street(f: &layout::Facade) -> Result<Front, String> {
    let facing = match f.facing.rem_euclid(360.) {
        0. => Facing { axis: 0, sign: 1. },
        90. => Facing { axis: 1, sign: 1. },
        180. => Facing { axis: 0, sign: -1. },
        270. => Facing { axis: 1, sign: -1. },
        _ => {
            return Err(format!(
                "facing {}: only walls along x or y (0, 90, 180, 270) can be built so far",
                f.facing
            ));
        }
    };
    Ok(Front {
        facing,
        left: f.corner[1 - facing.axis],
        bottom: f.corner[2],
    })
}

/// The plane that the wall of room `to` behind `rect` of a facade reaches up to, and the line of
/// that wall there, which must hold `rect` whole, and all along it.
fn leads_to(
    to: &str,
    (facing, face): (Facing, f32),
    rect: Rect,
    building: &layout::Building,
) -> Result<(f32, [Line; 2]), String> {
    let (storey, room) = room_named(to, building).ok_or(format!("unknown room {to}"))?;
    let plane = match facing.sign > 0. {
        true => room.max[facing.axis],
        false => room.min[facing.axis],
    };
    let depth = (face - plane) * facing.sign;
    let along = 1 - facing.axis;
    let low = Vec2::new(room.min[along], storey.z[0]);
    let high = Vec2::new(room.max[along], storey.z[1]);
    if depth <= 0. || depth > MAX_WALL {
        return Err(format!(
            "the wall of {to} is {depth} units behind the facade, not 0 to {MAX_WALL}"
        ));
    }
    if rect.min.cmplt(low).any() || rect.max.cmpgt(high).any() {
        return Err(format!("it reaches out of the wall of {to}"));
    }
    let lining = crate::profile::lining(room, storey.z)?;
    lining.clear(rect, (facing.axis, plane))?;
    Ok((plane, rounds::behind(room, facing, rect, storey.z)?))
}

/// The room of that id, in whichever storey it is.
pub(crate) fn room_named<'a>(
    id: &str,
    building: &'a layout::Building,
) -> Option<(&'a layout::Storey, &'a layout::Room)> {
    let rooms = building.storeys.iter();
    let mut rooms = rooms.flat_map(|s| s.rooms.iter().map(move |r| (s, r)));
    rooms.find(|(_, r)| r.id == id)
}

/// The line through the middle of what stands in an opening, `area` of its wall; its depth
/// counts from the plane at `face`. A fixed window keeps to the front of the wall, all else is
/// flat. A door that turns, and the casing of a window that does, may stand proud of a flat wall.
fn middle(
    (depth, kit, area): (Option<f32>, &Contents, Rect),
    (wall, face): (&Wall, f32),
) -> Result<Line, String> {
    // Rooms may touch, with a flat wall of no thickness between them.
    let touch = wall.is_flat() && wall.front == Line::flat(face);
    let thinnest = wall.thinnest(area);
    if thinnest < 0. || (thinnest == 0. && !touch) {
        return Err("the front of the wall reaches its back there".to_owned());
    }
    if kit.panes.is_empty() && kit.leaf.is_none() && kit.entities.is_empty() {
        return Ok(Line::flat(face));
    }
    let from = match kit.leaf.is_none() && kit.entities.is_empty() {
        true => {
            let panes = contents::Glazed::outlines(&kit.panes);
            wall.front
                .chords(|run| crate::window::knots(area, &panes, run))
        }
        false => Line::flat(face),
    };
    let half = match &kit.leaf {
        Some(leaf) if !wall.is_flat() => {
            let casing = leaf.casing.as_ref().map_or(0., |c| c.depth);
            leaf.thickness.max(casing) / 2.
        }
        Some(leaf) if depth.is_some() && matches!(leaf.motion, Motion::Slide(_)) => {
            leaf.thickness / 2.
        }
        Some(_) => 0.,
        None => kit.frame.as_ref().map_or(0., |f| f.depth) / 2.,
    };
    wall.stand(area, Filling { from, depth, half })
}

/// The rectangle an opening takes in a wall `width` by `height`, if it fits.
fn fitted(
    o: &WallOpening,
    kit: &Contents,
    seen: Front,
    [width, height]: [f32; 2],
) -> Result<Rect, String> {
    if o.x < 0. || o.x + kit.width > width {
        return Err(format!(
            "{} wide at x {} does not fit the {width}-unit wall",
            kit.width, o.x
        ));
    }
    if o.y < 0. || o.y + kit.height > height {
        return Err(format!(
            "{} high at y {} does not fit the wall, {height} high",
            kit.height, o.y
        ));
    }
    Ok(seen.rect([o.x, o.y], Vec2::new(kit.width, kit.height)))
}

/// An opening of a wall over `rect` of it, whose depth counts from the plane at `face`.
fn slot(
    (opening, rect): (Contents, Rect),
    listed: &WallOpening,
    (wall, face): (Wall, f32),
) -> Result<PlacedOpening, String> {
    let middle = middle((listed.depth, &opening, rect), (&wall, face))?;
    Ok(PlacedOpening {
        at: [(rect.min.x + rect.max.x) / 2., rect.min.y],
        opening,
        choices: Choices {
            slide: listed.slide,
            turn: listed.turn,
            hinge: listed.hinge,
            opens: listed.opens,
        },
        to: None,
        wall,
        middle,
    })
}

/// A leaf that slides along a wall that bends stays inside it, all of it (`whole`).
fn slides_inside(slot: &PlacedOpening, whole: &Wall) -> Result<(), String> {
    let leaf = slot.opening.leaf.as_ref();
    let Some((leaf, Motion::Slide(own))) = leaf.map(|l| (l, l.motion)) else {
        return Ok(());
    };
    if whole.is_flat() {
        return Ok(());
    }
    let slide = slot.choices.slide.unwrap_or(own);
    let parked = crate::slide::parked(slot.hole().rect, whole.facing, slide);
    let open = Filling {
        from: slot.middle.clone(),
        depth: Some(0.),
        half: leaf.thickness / 2.,
    };
    match whole.stand(parked, open) {
        Ok(_) => Ok(()),
        Err(_) => Err("its leaf sticks out of the wall, which bends, when it is open".to_owned()),
    }
}

/// A room's wall on `side`, as seen from inside.
pub(crate) fn wall_seen(room: &layout::Room, side: &str, floor: f32) -> Front {
    let out = Facing::parse(side).expect("a wall side");
    Front::inside(out, (room.min, room.max), floor)
}

/// Where a room is lowered: its storey, the storey above it and its path.
#[derive(Clone, Copy)]
struct Site<'a> {
    storey: &'a layout::Storey,
    above: Option<&'a layout::Storey>,
    path: &'a str,
}

/// A room's panels, fixtures, openings and links, the openings and links recorded on the
/// storey (`out`).
fn lower_room(
    room: &layout::Room,
    style: &Style,
    site: Site,
    catalog: &Catalog,
    out: &mut plan::Storey,
) -> Result<plan::Room, String> {
    let path = site.path;
    if (0..2).any(|a| room.max[a] <= room.min[a]) {
        return Err(format!("{path}: max must exceed min"));
    }
    let style = room.style.over(style);
    let panels = panels(room, &style, catalog).map_err(|e| format!("{path}: {e}"))?;
    let z = site.storey.z;
    let lining = crate::profile::lining(room, z).map_err(|e| format!("{path}/{e}"))?;
    let mut fixtures = Vec::new();
    for (surface, s) in [("ceiling", &room.ceiling), ("floor", &room.floor)] {
        let listed = s.iter().flat_map(|s| &s.fixtures);
        let at = format!("{path}/{surface}");
        let on = (surface, None, (room, &lining, z));
        fixtures.extend(lower_fixtures(listed, on, &at, catalog)?);
    }
    for (side, key, wall) in room.walls() {
        let at = format!("{path}/{key}");
        let seen = wall_seen(room, side, site.storey.z[0]);
        let listed = wall.fixtures.iter();
        let on = (side, Some(seen), (room, &lining, z));
        fixtures.extend(lower_fixtures(listed, on, &at, catalog)?);
        for (n, opening) in wall.openings.iter().enumerate() {
            let at = format!("{at}/openings/{n}");
            let wall = WallSite { room, side, site };
            lower_opening(opening, (wall, &at), catalog, out).map_err(|e| format!("{at}: {e}"))?;
        }
    }
    for (n, link) in room.links.iter().enumerate() {
        let name = link.id.clone().unwrap_or_else(|| n.to_string());
        let at = format!("{path}/links/{name}");
        let placed = lower_link(link, room, site, catalog).map_err(|e| format!("{at}: {e}"))?;
        out.links.push(PlacedLink { path: at, ..placed });
    }
    for (i, wall) in room.partitions.iter().enumerate() {
        wall.check(
            glam::Vec2::from(room.max) - glam::Vec2::from(room.min),
            catalog,
        )
        .map_err(|e| format!("{path}/partitions/{i}: {e}"))?;
    }
    Ok(plan::Room {
        outline: crate::building::footprint::checked(room).map_err(|e| format!("{path}: {e}"))?,
        partitions: room.partitions.clone(),
        id: room.id.clone(),
        min: room.min,
        max: room.max,
        panels,
        fixtures,
        lining,
    })
}

/// Floor, ceiling and wall panels through the cascade, each wall with its slab thickness.
fn panels(room: &layout::Room, style: &Style, catalog: &Catalog) -> Result<Panels, String> {
    let known = |id: &str| {
        catalog.finishes(id)?;
        catalog
            .panel(id)
            .map(|p| (id.to_owned(), p.thickness))
            .ok_or(format!("unknown panel {id}"))
    };
    let pick = |own: Option<&String>, inherited: &Option<String>| {
        known(own.or(inherited.as_ref()).map_or("", String::as_str))
    };
    let floor = pick(
        room.floor.as_ref().and_then(|s| s.panel.as_ref()),
        &style.floor,
    )?
    .0;
    let ceiling = pick(
        room.ceiling.as_ref().and_then(|s| s.panel.as_ref()),
        &style.ceiling,
    )?
    .0;
    let mut walls = Vec::new();
    for side in SIDES {
        let wall = room.wall(side);
        let (id, own) = pick(wall.and_then(|w| w.panel.as_ref()), &style.walls)?;
        let thickness = wall
            .and_then(|w| w.thickness)
            .or(style.thickness)
            .unwrap_or(own);
        walls.push((id, thickness));
    }
    let walls = walls.try_into().expect("four sides");
    Ok(Panels {
        floor,
        ceiling,
        walls,
    })
}

/// A room with its curved surfaces and storey heights.
type Within<'a> = (&'a layout::Room, &'a crate::profile::Lining, [f32; 2]);

/// How far into the room `surface` stands off its box where a fixture is, `at` from its min
/// corner or in its middle.
fn inset((room, lining, z): Within, surface: &str, at: Option<[f32; 2]>) -> f32 {
    let (min, max) = (
        glam::Vec3::new(room.min[0], room.min[1], z[0]),
        glam::Vec3::new(room.max[0], room.max[1], z[1]),
    );
    let facing = match surface {
        "floor" => Facing { axis: 2, sign: 1. },
        "ceiling" => Facing { axis: 2, sign: -1. },
        side => {
            let out = Facing::parse(side).expect("a wall side");
            Facing {
                axis: out.axis,
                sign: -out.sign,
            }
        }
    };
    let (a, b) = facing.tangents();
    let at = at.unwrap_or([(max - min)[a] / 2., (max - min)[b] / 2.]);
    let place = Vec2::new(min[a] + at[0], min[b] + at[1]);
    let plane = if facing.sign > 0. {
        min[facing.axis]
    } else {
        max[facing.axis]
    };
    let side = facing.axis * 2 + usize::from(facing.sign < 0.);
    let line = match surface {
        "floor" => lining.floor.clone(),
        "ceiling" => lining.ceiling.clone(),
        _ => lining.walls[side].clone(),
    };
    if let Some(line) = line {
        return (line.at(place) - plane) * facing.sign;
    }
    if facing.axis == 2 || room.outline.is_empty() {
        return 0.;
    }
    let out = Facing {
        axis: facing.axis,
        sign: -facing.sign,
    };
    let along = Some((place.x, place.x));
    rounds::wall(&rounds::corners(room), out, along)
        .map_or(0., |(line, _)| (line.at(place) - plane) * facing.sign)
}

fn lower_fixtures<'a>(
    listed: impl Iterator<Item = &'a layout::Fixture>,
    (surface, wall, within): (&str, Option<Front>, Within),
    path: &str,
    catalog: &Catalog,
) -> Result<Vec<RoomFixture>, String> {
    listed
        .enumerate()
        .map(|(n, f)| {
            let path = format!("{path}/fixtures/{n}");
            let kit = catalog
                .fixture(&f.fixture)
                .ok_or(format!("{path}: unknown fixture {}", f.fixture))?;
            let circuit = f.circuit.as_ref().or(kit.circuit.as_ref());
            let off = f.off.as_ref().or(kit.off.as_ref());
            let health = f.health.or(kit.health).filter(|health| *health > 0);
            let off_look = kit.off_look.under(f.off_look);
            kit.check_lamp((circuit, off, health), !off_look.is_none(), catalog)
                .map_err(|e| format!("{path}: {e}"))?;
            let effects = kit.effects.under(&f.effects);
            if effects.any() && kit.light.is_none() {
                return Err(format!("{path}: effects: fixture {} has no light", kit.id));
            }
            if effects.sparks() && health.is_none() {
                return Err(format!(
                    "{path}: effects: sparks fly as a lamp breaks; give it health"
                ));
            }
            let look = kit.look.under(f.look);
            kit.check_look(look, catalog)
                .map_err(|e| format!("{path}: {e}"))?;
            let own = (f.switch.as_ref(), f.controls.as_ref());
            let switch =
                crate::switches::placed(kit, own, catalog).map_err(|e| format!("{path}: {e}"))?;
            let at = match (f.x, f.y) {
                (Some(x), Some(y)) => Some([x, y]),
                (None, None) => None,
                _ => return Err(format!("{path}: x and y go together")),
            };
            // The builders measure from the room's min corner.
            let at = at.map(|[x, y]| match wall {
                Some(seen) if seen.facing.right() < 0. => {
                    let along = 1 - seen.facing.axis;
                    [within.0.max[along] - within.0.min[along] - x, y]
                }
                _ => [x, y],
            });
            Ok(RoomFixture {
                off_look,
                fixture: f.fixture.clone(),
                surface: surface.to_owned(),
                at,
                inset: inset(within, surface, at),
                circuit: circuit.cloned(),
                off: off.cloned(),
                health,
                effects,
                switch,
                look,
                seats: crate::seats::Named {
                    name: f.seat_name.clone(),
                    group: f.seat_group.clone(),
                },
                path,
            })
        })
        .collect()
}

/// A wall of a room: the room, its side and where the room stands.
#[derive(Clone, Copy)]
struct WallSite<'a> {
    room: &'a layout::Room,
    side: &'static str,
    site: Site<'a>,
}

impl WallSite<'_> {
    fn facing(&self) -> Facing {
        Facing::parse(self.side).expect("a wall side")
    }
}

/// An opening fits its wall and joins the room it names.
fn lower_opening(
    opening: &WallOpening,
    (wall, path): (WallSite, &str),
    catalog: &Catalog,
    out: &mut plan::Storey,
) -> Result<(), String> {
    let (room, storey) = (wall.room, wall.site.storey);
    let along = 1 - wall.facing().axis;
    let seen = wall_seen(room, wall.side, storey.z[0]);
    let kit = contents::of(opening, catalog, seen.facing.right())?;
    let size = [room.max[along] - room.min[along], storey.z[1] - storey.z[0]];
    let rect = fitted(opening, &kit, seen, size)?;
    let to = opening.to.as_ref();
    let to = to.ok_or("it needs `to`, the room behind it; a street door goes on a facade")?;
    let other = storey.rooms.iter().find(|r| &r.id == to);
    let other = other.ok_or(format!("unknown room {to}"))?;
    if opening.stairs.is_some() {
        return Err("stairs: only an opening of a facade can have them".to_owned());
    }
    let outward = wall.facing();
    let [wall, whole] = joins(wall, other, rect)?;
    for own in [room, other] {
        let plane = match (own.id == room.id) == (outward.sign > 0.) {
            true => own.max[outward.axis],
            false => own.min[outward.axis],
        };
        let lining = crate::profile::lining(own, storey.z)?;
        lining.clear(rect, (outward.axis, plane))?;
    }
    // A wall that curves with height bends along the height.
    let over = match wall.front.run() {
        1 if !wall.front.is_flat() => (rect.min.y, rect.max.y),
        _ => (rect.min.x, rect.max.x),
    };
    let near = wall.front.furthest(over, wall.facing.sign);
    let placed = slot((kit, rect), opening, (wall, near))?;
    slides_inside(&placed, &whole)?;
    out.doors.push(InteriorDoor {
        path: path.to_owned(),
        rooms: [room.id.clone(), to.clone()],
        outward,
        placed,
    });
    Ok(())
}

/// The wall between a room and the one across it, from the first to the other: that one faces it
/// within the joining gap and spans the opening. First as it is at the opening, then all of it.
fn joins(wall: WallSite, other: &layout::Room, rect: Rect) -> Result<[Wall; 2], String> {
    let out = wall.facing();
    let facing = Facing {
        axis: out.axis,
        sign: -out.sign,
    };
    let along = 1 - out.axis;
    let apart = || format!("{} is not across this wall", other.id);
    if rect.min.x < other.min[along] || rect.max.x > other.max[along] {
        return Err(apart());
    }
    let z = wall.site.storey.z;
    let [front, front_all] = rounds::behind(wall.room, out, rect, z)?;
    let [back, back_all] = rounds::behind(other, facing, rect, z)?;
    let walls = [(front, back), (front_all, back_all)].map(|(front, back)| Wall {
        facing,
        front,
        back,
    });
    match (0. ..=MAX_GAP).contains(&walls[0].thinnest(rect)) {
        true => Ok(walls),
        false => Err(apart()),
    }
}

/// A stairs or ladder stands inside its room, climbs to a storey above, and its foot lies
/// under a room of that storey.
fn lower_link(
    link: &layout::Link,
    room: &layout::Room,
    site: Site,
    catalog: &Catalog,
) -> Result<PlacedLink, String> {
    if catalog.stairs(&link.link).is_none() && catalog.ladder(&link.link).is_none() {
        return Err(format!("unknown stairs or ladder {}", link.link));
    }
    let keys = link.style.is_some() || link.thickness.is_some() || link.beam.is_some();
    if catalog.ladder(&link.link).is_some() && keys {
        return Err("a ladder has no style, thickness or beam".to_owned());
    }
    let thickness = link
        .thickness
        .unwrap_or_else(layout::default_step_thickness);
    if thickness <= 0. {
        return Err("thickness must be over 0".to_owned());
    }
    let hollow = link.style == Some(layout::StairStyle::Hollow);
    let beam = link.beam.unwrap_or(0.);
    if beam != 0. && !hollow {
        return Err("only hollow stairs have a beam".to_owned());
    }
    let width = catalog.stairs(&link.link).map_or(0., |kit| kit.width);
    if beam < 0. || beam > 0. && beam * 2. >= width {
        return Err(format!(
            "beam must be from 0 to under half the width, {width}"
        ));
    }
    if link.yaw.rem_euclid(90.) != 0. {
        return Err("yaw must be a multiple of 90".to_owned());
    }
    let foot = [room.min[0] + link.x, room.min[1] + link.y];
    if (0..2).any(|a| !(room.min[a]..=room.max[a]).contains(&foot[a])) {
        return Err(format!("x {} y {} is outside the room", link.x, link.y));
    }
    let above = site.above.ok_or("no storey above it")?;
    let under = |r: &layout::Room| (0..2).all(|a| (r.min[a]..=r.max[a]).contains(&foot[a]));
    if !above.rooms.iter().any(under) {
        return Err("no room above its foot".to_owned());
    }
    Ok(PlacedLink {
        path: String::new(),
        ladder: catalog.ladder(&link.link).is_some(),
        link: link.link.clone(),
        origin: [foot[0], foot[1], site.storey.z[0]],
        yaw: link.yaw,
        hollow: hollow.then_some(thickness),
        beam,
    })
}

/// An opening between two rooms is declared once: from one room, not again from the other.
fn check_doors_once(storey: &plan::Storey, path: &str) -> Result<(), String> {
    for (i, a) in storey.doors.iter().enumerate() {
        let twice = storey.doors[i + 1..].iter().any(|b| {
            b.rooms[0] == a.rooms[1]
                && b.rooms[1] == a.rooms[0]
                && (b.placed.at[0] - a.placed.at[0]).abs() < 1.
        });
        if twice {
            return Err(format!(
                "{path}: the opening between {} and {} at {} is declared from both rooms",
                a.rooms[0], a.rooms[1], a.placed.at[0]
            ));
        }
    }
    Ok(())
}
