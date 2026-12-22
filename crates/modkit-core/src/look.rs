//! A material with some of its values changed: `wood/wooddoor015a?tint=160,60,50&gloss=0.2`.
//!
//! The changes are written into the name, after the material they start from. The name is all a
//! surface has, so equal looks are one material wherever they come from, and whatever is known
//! of a material by its name ([`base`]) holds for its looks: its surface property, its
//! reflectivity, its `.vmt`.

/// What a look changes; a value left out is the material's own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// Times the material's colour, 255 leaving it as it is.
    pub tint: Option<[u8; 3]>,
    /// Times the material's opacity.
    pub opacity: Option<f32>,
    /// Times the strength of its reflection; above 0 one without a reflection gets one.
    pub gloss: Option<f32>,
    /// Its light whatever falls on it, 1 the material as it is and 0 no light of its own.
    pub glow: Option<f32>,
}

const MARK: char = '?';

/// The material a name starts from: itself, unless it has a look.
pub fn base(name: &str) -> &str {
    name.split_once(MARK).map_or(name, |(base, _)| base)
}

/// The look of a name; `None` for a plain material or one that is not written right.
pub fn of(name: &str) -> Option<Look> {
    name.contains(MARK)
        .then(|| Look::parse(name).ok())?
        .map(|(_, look)| look)
}

/// Whether what a name stands for lets light through because its look makes it.
pub fn is_see_through(name: &str) -> bool {
    of(name)
        .and_then(|look| look.opacity)
        .is_some_and(|o| o < 1.)
}

/// `material` with the look `name` has, in place of one of its own.
pub fn carry(name: &str, material: &str) -> String {
    of(name).unwrap_or_default().name(base(material))
}

/// The keyvalue that gives an entity's model a look, written as after the `?` of a name.
pub const KEY: &str = "materiallook";

/// Gives the surfaces of a model the look of its instance.
pub fn dress<'a>(look: &str, surfaces: impl IntoIterator<Item = &'a mut crate::Surface>) {
    if look.is_empty() {
        return;
    }
    for surface in surfaces {
        surface.material = carry(look, &surface.material);
    }
}

impl Look {
    /// The material and the look of a name, or what is wrong with it.
    pub fn parse(name: &str) -> Result<(&str, Self), String> {
        let Some((base, changes)) = name.split_once(MARK) else {
            return Ok((name, Self::default()));
        };
        let mut look = Self::default();
        for change in changes.split('&') {
            let (key, value) = change
                .split_once('=')
                .ok_or_else(|| format!("{name}: {change:?} is not a key=value"))?;
            let wrong = || format!("{name}: {key} {value:?} is not right");
            let number = || value.parse::<f32>().map(Some).map_err(|_| wrong());
            match key {
                "tint" => {
                    let parts = value.split(',').map(|v| v.parse::<u8>());
                    let parts: Vec<u8> = parts.collect::<Result<_, _>>().map_err(|_| wrong())?;
                    look.tint = Some(parts.try_into().map_err(|_| wrong())?);
                }
                "opacity" => look.opacity = number()?,
                "gloss" => look.gloss = number()?,
                "glow" => look.glow = number()?,
                _ => return Err(format!("{name}: a look has no {key}")),
            }
        }
        look.check().map_err(|e| format!("{name}: {e}"))?;
        Ok((base, look))
    }

    /// Refuses values nothing can have.
    pub fn check(&self) -> Result<(), String> {
        if let Some(o) = self.opacity.filter(|o| !(0. ..=1.).contains(o)) {
            return Err(format!("opacity {o}: must be 0 to 1"));
        }
        for (key, value) in [("gloss", self.gloss), ("glow", self.glow)] {
            if let Some(v) = value.filter(|v| !(v.is_finite() && *v >= 0.)) {
                return Err(format!("{key} {v}: must be 0 or more"));
            }
        }
        Ok(())
    }

    /// The one name of `material` with this look; its plain name if it changes nothing.
    pub fn name(&self, material: &str) -> String {
        let mut changes = Vec::new();
        if let Some([r, g, b]) = self.tint.filter(|t| *t != [255; 3]) {
            changes.push(format!("tint={r},{g},{b}"));
        }
        // Not so for the others: 1 turns on a reflection and 0 off a light of its own.
        let opacity = self.opacity.filter(|o| *o != 1.);
        let numbers = [
            ("opacity", opacity),
            ("gloss", self.gloss),
            ("glow", self.glow),
        ];
        for (key, value) in numbers {
            // A negative zero is one with zero.
            changes.extend(value.map(|v| format!("{key}={}", v + 0.)));
        }
        let material = material.to_ascii_lowercase();
        match changes.is_empty() {
            true => material,
            false => format!("{material}{MARK}{}", changes.join("&")),
        }
    }

    /// This look with what `over` changes in place of its own.
    pub fn under(self, over: Self) -> Self {
        Self {
            tint: over.tint.or(self.tint),
            opacity: over.opacity.or(self.opacity),
            gloss: over.gloss.or(self.gloss),
            glow: over.glow.or(self.glow),
        }
    }

    /// Its colour as a factor of light.
    pub fn linear_tint(&self) -> glam::Vec3 {
        let tint = self.tint.unwrap_or([255; 3]);
        glam::Vec3::from_array(tint.map(|c| (f32::from(c) / 255.).powf(2.2)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_holds_its_look_and_equal_looks_have_one() {
        let look = Look {
            tint: Some([160, 60, 50]),
            opacity: Some(85. / 255.),
            gloss: Some(1.),
            glow: Some(0.),
        };
        let name = look.name("Wood/Door");
        assert_eq!(base(&name), "wood/door");
        assert_eq!(Look::parse(&name), Ok(("wood/door", look)), "{name}");
        assert_eq!(of(&name), Some(look));
        assert!(is_see_through(&name));
        let same = Look {
            tint: Some([255; 3]),
            opacity: Some(1.),
            ..Look::default()
        };
        assert_eq!(same.name("wood/door"), "wood/door");
        assert_eq!((base("wood/door"), of("wood/door")), ("wood/door", None));
        // Keys in any order come to the same name.
        let turned = "a/b?glow=0.5&tint=1,2,3";
        assert_eq!(of(turned).unwrap().name("a/b"), "a/b?tint=1,2,3&glow=0.5");
    }

    #[test]
    fn a_look_is_carried_to_another_material() {
        assert_eq!(carry("a/b?gloss=2", "c/d"), "c/d?gloss=2");
        assert_eq!(carry("a/b?gloss=2", "c/d?gloss=2"), "c/d?gloss=2");
        assert_eq!(carry("a/b", "c/d"), "c/d");
    }

    #[test]
    fn a_wrong_look_says_what_is_wrong() {
        for (name, says) in [
            ("a/b?shine=1", "no shine"),
            ("a/b?tint=1,2", "tint"),
            ("a/b?tint=1,2,300", "tint"),
            ("a/b?opacity=1.5", "0 to 1"),
            ("a/b?gloss=-1", "0 or more"),
            ("a/b?glow=NaN", "0 or more"),
            ("a/b?", "key=value"),
        ] {
            let error = Look::parse(name).unwrap_err();
            assert!(error.contains(says), "{error}");
        }
    }

    #[test]
    fn a_model_is_dressed_and_a_look_goes_over_another_key_by_key() {
        let under = Look {
            tint: Some([1, 2, 3]),
            gloss: Some(1.),
            ..Look::default()
        };
        let over = Look {
            gloss: Some(0.5),
            glow: Some(1.),
            ..Look::default()
        };
        let both = under.under(over);
        assert_eq!(
            (both.tint, both.gloss, both.glow),
            (Some([1, 2, 3]), Some(0.5), Some(1.))
        );
        let surface = |material: &str| crate::Surface {
            background: false,
            material: material.into(),
            lightmap: None,
            vertices: Vec::new(),
            indices: Vec::new(),
            flex_source: None,
        };
        let mut surfaces = [surface("a/b"), surface("c/d?gloss=2")];
        dress("", &mut surfaces);
        assert_eq!(surfaces[0].material, "a/b");
        dress("?tint=1,2,3", &mut surfaces);
        let names = surfaces.map(|s| s.material);
        assert_eq!(names, ["a/b?tint=1,2,3", "c/d?tint=1,2,3"]);
        let mut model = crate::ModelInstance {
            model: "M.mdl".into(),
            look: "?glow=1".into(),
            ..Default::default()
        };
        assert_eq!(model.asset_key(), "m.mdl#0?glow=1");
        model.body = 2;
        assert_eq!(model.asset_key(), "m.mdl#0@2?glow=1");
    }
}
