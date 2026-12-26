//! Player-ally speech (SDK 2013 ai_playerally.cpp CAI_PlayerAlly::SpeakIfAllowed /
//! IsAllowedToSpeak / IsOkToSpeak and ai_speech.cpp CAI_Expresser): citizens, rebels,
//! Barney and Alyx answer concepts (TLK_WOUND, TLK_STARTCOMBAT, ...) through the response
//! rules in scripts/talker (`talker::Talker`), and so do those whom the player uses. A scene
//! answer plays as a scene of the speaker's own, with its face and gestures.
use super::talker::{Chosen, CriteriaSet, OnMap, ResponseKind, Talker, CONCEPT_WEIGHT};
use source_assets::scenes::{ChoreoScene, Event, EventType};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// sv_npc_talker_maxdist: allies farther from the player stay quiet (non-priority).
pub const TALKER_MAX_DIST: f32 = 1024.;
/// How long a `speak`/`sentence` line holds the speaker and the friendly talk semaphore
/// (an estimate: the wave length is not known to the simulation); scene responses use
/// their scene's length.
const SPEAK_SECONDS: f64 = 2.5;

/// ConceptInfo_t rows of g_ConceptInfos for the concepts spoken here: (concept,
/// SPEECH_PRIORITY, minConceptDelay, maxConceptDelay); -1 = no delay. Category delays are
/// -1 for all of them.
const CONCEPTS: [(&str, bool, f32, f32); 5] = [
    ("TLK_WOUND", false, -1., -1.),
    ("TLK_ENEMY_DEAD", false, -1., -1.),
    ("TLK_STARTCOMBAT", false, 30., 0.),
    ("TLK_HIDEANDRELOAD", true, 45., 60.),
    ("TLK_PLPUSH", true, 15., 30.),
];

/// What the player's use and what he throws is answered with.
const ANSWER_CONCEPTS: [&str; 4] = ["TLK_USE", HELLO, "TLK_IDLE", HIT_BY_PLAYER];
/// Something that the player threw hit him.
pub const HIT_BY_PLAYER: &str = "TLK_PLYR_PHYSATK";
const HELLO: &str = "TLK_HELLO";

/// What [`Speaker::criteria`] always has a value for.
const KNOWN_CRITERIA: [&str; 13] = [
    "concept",
    "randomnum",
    "health",
    "healthfrac",
    "npcstate",
    "enemy",
    "timesincecombat",
    "seeplayer",
    "seenbyplayer",
    "weapon",
    "distancetoplayer",
    "playerhealth",
    "playerhealthfrac",
];

/// What a speaker contributes to the criteria set (ModifyOrAppendCriteria).
pub struct Speaker<'a> {
    pub id: usize,
    pub classname: &'a str,
    pub name: &'a str,
    pub health: f32,
    pub max_health: f32,
    /// "Idle", "Alert", "Combat" ...
    pub npc_state: String,
    pub enemy: Option<&'a str>,
    pub weapon: Option<String>,
    pub distance_to_player: f32,
    pub sees_player: bool,
    /// In the player's view cone and in sight.
    pub seen_by_player: bool,
    pub map: &'a str,
    /// "male" / "female" ($gender in scene paths).
    pub gender: &'a str,
    pub gagged: bool,
    /// NPC_STATE_SCRIPT, or held by a scripted sequence.
    pub scripted: bool,
    /// In a scene that runs, in one with a line still to come, and speaking there.
    pub in_scene: bool,
    pub words_due: bool,
    pub scene_speech: bool,
    pub player_alive: bool,
    /// The global states and the contexts (`Scene::response_facts`).
    pub facts: &'a [(String, String)],
    pub now: f64,
}

impl Speaker<'_> {
    /// CAI_ExpresserHost_NPC_DoModifyOrAppendCriteria, with `since_combat` the seconds since the
    /// last enemy.
    fn criteria(
        &self,
        concept: &str,
        since_combat: f64,
        random: &mut dyn FnMut() -> f32,
    ) -> CriteriaSet {
        let mut set = CriteriaSet::default();
        set.append("concept", concept, CONCEPT_WEIGHT);
        set.append("randomnum", format!("{}", (random() * 101.) as i32), 1.);
        set.append("map", self.map, 1.);
        set.append("classname", self.classname, 1.);
        set.append("name", self.name, 1.);
        set.append("health", format!("{}", self.health as i32), 1.);
        set.append(
            "healthfrac",
            format!("{:.3}", self.health / self.max_health.max(1.)),
            1.,
        );
        set.append("npcstate", format!("[NPCState::{}]", self.npc_state), 1.);
        if let Some(enemy) = self.enemy {
            set.append("enemy", enemy, 1.);
            set.append("timesincecombat", "-1", 1.);
        } else {
            set.append("timesincecombat", format!("{since_combat:.6}"), 1.);
        }
        let flag = |on: bool| if on { "1" } else { "0" };
        set.append("seeplayer", flag(self.sees_player), 1.);
        set.append("seenbyplayer", flag(self.seen_by_player), 1.);
        set.append("weapon", self.weapon.as_deref().unwrap_or("none"), 1.);
        set.append(
            "distancetoplayer",
            format!("{:.6}", self.distance_to_player),
            1.,
        );
        // The player's health is not known here, only whether he has any.
        set.append("playerhealth", flag(self.player_alive), 1.);
        set.append("playerhealthfrac", flag(self.player_alive), 1.);
        for (name, value) in self.facts {
            set.append(name, value.as_str(), 1.);
        }
        set
    }
}

#[derive(Clone, Debug, Default)]
struct NpcSpeech {
    speaking_until: f64,
    /// Concept -> (respeak allowed after, spoke once with speakonce).
    history: BTreeMap<String, (f64, bool)>,
    /// GetLastEnemyTime.
    last_enemy_time: Option<f64>,
    last_schedule: Option<String>,
}

/// The ally speech manager (CAI_AllySpeechManager) and expressers.
#[derive(Clone, Debug, Default)]
pub struct AllySpeech {
    talker: Option<Talker>,
    /// Everything the loaded concepts can answer with on this map.
    responses: Vec<(ResponseKind, String)>,
    /// Scene path ($gender expanded, lowercase) -> the scene.
    scenes: BTreeMap<String, Arc<ChoreoScene>>,
    /// Global per-concept delays (ConceptDelayExpired).
    concept_until: BTreeMap<String, f64>,
    /// g_AIFriendliesTalkSemaphore: (holder, until).
    semaphore: Option<(usize, f64)>,
    npcs: BTreeMap<usize, NpcSpeech>,
    pub spoken: u64,
    pub refused: u64,
}

impl AllySpeech {
    /// Load the talker rules and the scenes that the concepts used here can answer with.
    pub fn load(vfs: Option<&source_assets::vpk::Vfs>, world: &modkit_core::World) -> Self {
        let Some(vfs) = vfs else {
            return Self::default();
        };
        let read = |p: &str| {
            vfs.read(p)
                .ok()
                .flatten()
                .map(|b| String::from_utf8_lossy(&b).into_owned())
        };
        let talker = Talker::load("scripts/talker/response_rules.txt", &read);
        let mut speech = Self {
            responses: Self::possible_responses(&talker, world),
            talker: Some(talker),
            ..Default::default()
        };
        let cache = (vfs.read("scenes/scenes.image").ok().flatten())
            .and_then(|b| source_assets::scenes::Cache::parse(b).ok());
        let paths = (speech.responses.iter())
            .filter(|(kind, _)| *kind == ResponseKind::Scene)
            .flat_map(|(_, path)| ["male", "female"].map(|gender| scene_path(path, gender)));
        if let Some(cache) = cache {
            speech.scenes = paths
                .filter_map(|path| {
                    let scene = cache.scene(&path).ok().flatten()?;
                    Some((path, Arc::new(scene)))
                })
                .collect();
        }
        speech
    }
    /// What the rules can answer: to CONCEPTS on every map, whoever may be spawned there, and to
    /// the player what the map has the characters for.
    fn possible_responses(
        talker: &Talker,
        world: &modkit_core::World,
    ) -> Vec<(ResponseKind, String)> {
        let concepts: Vec<&str> = CONCEPTS.iter().map(|c| c.0).collect();
        let mut responses = talker.responses_for_concepts(&concepts);
        let mut known = CriteriaSet::default();
        for key in KNOWN_CRITERIA {
            known.append(key, "", 1.);
        }
        let map = OnMap::new(world);
        let asked = map.interjections.iter().map(String::as_str);
        let concepts: Vec<&str> = ANSWER_CONCEPTS.into_iter().chain(asked).collect();
        responses.extend(talker.responses_on_map(&concepts, &map, &known));
        responses
    }
    /// The sound cues these answers can play (audio preload) plus the death sounds.
    pub fn cues(&self) -> Vec<String> {
        let speaks = |e: &&Event| e.kind == EventType::Speak && !e.parameters[0].is_empty();
        let mut cues: Vec<String> = (self.scenes.values())
            .flat_map(|scene| scene.events.iter().filter(speaks))
            .map(|e| e.parameters[0].clone())
            .collect();
        cues.extend(
            (self.responses.iter())
                .filter(|(kind, _)| *kind == ResponseKind::Speak)
                .map(|(_, cue)| cue.clone()),
        );
        cues.extend(["NPC_Citizen.Die", "npc_barney.die", "npc_alyx.die"].map(String::from));
        cues.sort();
        cues.dedup();
        cues
    }
    /// The gestures and sequences that these scenes move a speaker of `gender` with.
    pub fn clips(&self, gender: &str) -> BTreeSet<String> {
        let other = if gender == "female" {
            "/male01/"
        } else {
            "/female01/"
        };
        (self.scenes.iter())
            .filter(|(path, _)| !path.contains(other))
            .flat_map(|(_, scene)| &scene.events)
            .filter(|e| matches!(e.kind, EventType::Gesture | EventType::Sequence))
            .filter(|e| !e.parameters[0].is_empty() && !e.name.eq_ignore_ascii_case("NULL"))
            .map(|e| e.parameters[0].to_lowercase())
            .collect()
    }
    /// GatherEnemyConditions: TLK_STARTCOMBAT when an enemy is seen and the last enemy
    /// was more than 30 s ago (or never); remembers the enemy time.
    pub fn start_combat(&mut self, id: usize, has_enemy: bool, sees_enemy: bool, now: f64) -> bool {
        let npc = self.npcs.entry(id).or_default();
        let start = sees_enemy && npc.last_enemy_time.is_none_or(|t| now - t > 30.);
        if has_enemy {
            npc.last_enemy_time = Some(now);
        }
        start
    }
    /// OnStartSchedule: true when `schedule` just started.
    pub fn schedule_started(&mut self, id: usize, schedule: Option<&str>) -> bool {
        let npc = self.npcs.entry(id).or_default();
        let changed = npc.last_schedule.as_deref() != schedule;
        npc.last_schedule = schedule.map(str::to_owned);
        changed && schedule.is_some()
    }
    /// CAI_PlayerAlly::SpeakIfAllowed(concept): what the speaker says, if he may and a rule
    /// answers, else why not. `random` draws in [0, 1).
    pub fn speak(
        &mut self,
        concept: &str,
        speaker: &Speaker,
        random: &mut dyn FnMut() -> f32,
    ) -> Result<Spoken, &'static str> {
        let priority = CONCEPTS.iter().any(|c| c.0 == concept && c.1);
        let refusal = (self.not_talking(speaker, priority))
            .or_else(|| self.others_talk(speaker).filter(|_| !priority))
            .or_else(|| speaker.in_scene.then_some("in_scene"))
            .or_else(|| self.too_soon(concept, speaker));
        self.speak_unless(refusal, concept, speaker, random)
    }
    /// What he answers to something the player does to him.
    pub fn answer(
        &mut self,
        concept: &str,
        speaker: &Speaker,
        random: &mut dyn FnMut() -> f32,
    ) -> Result<Spoken, &'static str> {
        let refusal = (self.not_answering(speaker)).or_else(|| self.others_talk(speaker));
        self.speak_unless(refusal, concept, speaker, random)
    }
    /// SpeakIfAllowed(TLK_USE), as Barney and Alyx answer the player's use.
    pub fn speak_when_used(
        &mut self,
        speaker: &Speaker,
        random: &mut dyn FnMut() -> f32,
    ) -> Result<Spoken, &'static str> {
        let refusal = (self.not_answering(speaker)).or_else(|| self.too_soon("TLK_USE", speaker));
        self.speak_unless(refusal, "TLK_USE", speaker, random)
    }
    /// CAI_PlayerAlly::SelectPlayerUseSpeech, a citizen's answer to the player's use: what the
    /// rules have for it, else a greeting the first time and small talk later.
    pub fn answer_use(
        &mut self,
        speaker: &Speaker,
        random: &mut dyn FnMut() -> f32,
    ) -> Result<Spoken, &'static str> {
        let refusal = self.not_answering(speaker);
        let greeted = (self.npcs.get(&speaker.id)).is_some_and(|n| n.history.contains_key(HELLO));
        let answer = self.speak_unless(refusal, "TLK_USE", speaker, random);
        if refusal.is_some() || answer.is_ok() {
            return answer;
        }
        self.respond(if greeted { "TLK_IDLE" } else { HELLO }, speaker, random)
    }
    /// IsOkToSpeak's reasons that hold for his own talk and for answers.
    fn not_talking(&self, speaker: &Speaker, priority: bool) -> Option<&'static str> {
        let speaking = (self.npcs.get(&speaker.id)).is_some_and(|n| speaker.now < n.speaking_until);
        if speaker.health <= 0. || speaker.gagged {
            Some("dead_or_gagged")
        } else if speaker.scripted {
            Some("scripted")
        } else if priority {
            None
        } else if speaking || speaker.scene_speech {
            Some("speaking")
        } else if speaker.distance_to_player > TALKER_MAX_DIST {
            Some("far_from_player")
        } else {
            None
        }
    }
    /// g_AIFriendliesTalkSemaphore: one ally talks at a time. Who is used answers all the same
    /// (m_bDontUseSemaphore).
    fn others_talk(&self, speaker: &Speaker) -> Option<&'static str> {
        let (holder, until) = self.semaphore?;
        (holder != speaker.id && speaker.now < until).then_some("semaphore")
    }
    /// IsOkToSpeakInResponseToPlayer but for the semaphore.
    fn not_answering(&self, speaker: &Speaker) -> Option<&'static str> {
        (self.not_talking(speaker, false)).or_else(|| speaker.words_due.then_some("in_scene"))
    }
    /// The concept's own delay for everybody, and CanSpeakConcept: speakonce and respeakdelay of
    /// the speaker's last answer to it.
    fn too_soon(&self, concept: &str, speaker: &Speaker) -> Option<&'static str> {
        let now = speaker.now;
        if self.concept_until.get(concept).is_some_and(|&t| now < t) {
            return Some("concept_delay");
        }
        let last = self.npcs.get(&speaker.id)?.history.get(concept)?;
        (last.1 || now < last.0).then_some("respeak")
    }
    fn speak_unless(
        &mut self,
        refusal: Option<&'static str>,
        concept: &str,
        speaker: &Speaker,
        random: &mut dyn FnMut() -> f32,
    ) -> Result<Spoken, &'static str> {
        if let Some(reason) = refusal {
            self.refused += 1;
            return Err(reason);
        }
        self.respond(concept, speaker, random)
    }
    /// CAI_Expresser::Speak.
    fn respond(
        &mut self,
        concept: &str,
        speaker: &Speaker,
        random: &mut dyn FnMut() -> f32,
    ) -> Result<Spoken, &'static str> {
        let found = self.find(concept, speaker, random)?;
        Ok(self.dispatch(concept, speaker, found, random))
    }
    /// SpeakFindResponse: the rules' best answer.
    pub fn find(
        &mut self,
        concept: &str,
        speaker: &Speaker,
        random: &mut dyn FnMut() -> f32,
    ) -> Result<Found, &'static str> {
        let now = speaker.now;
        let last_enemy = (self.npcs.get(&speaker.id)).and_then(|n| n.last_enemy_time);
        let since_combat = last_enemy.map_or(999_999., |t| now - t);
        let set = speaker.criteria(concept, since_combat, random);
        let chosen = self
            .talker
            .as_mut()
            .and_then(|t| t.find_best(&set, random))
            .ok_or("no_rule")?;
        let odds = chosen.params.odds;
        if odds.is_some_and(|odds| odds < 100 && ((random() * 100.) as i32) < odds) {
            return Err("odds");
        }
        let (line, seconds) = self.line(&chosen, speaker.gender)?;
        Ok(Found {
            chosen,
            line,
            seconds,
        })
    }
    /// SpeakDispatchResponse: what speaking it holds up.
    pub fn dispatch(
        &mut self,
        concept: &str,
        speaker: &Speaker,
        found: Found,
        random: &mut dyn FnMut() -> f32,
    ) -> Spoken {
        let Found {
            chosen,
            line,
            seconds,
        } = found;
        let now = speaker.now;
        // Speaking holds the speaker and the semaphore; the group delay follows it.
        let delay = chosen
            .params
            .delay
            .map_or(2.8 + 0.4 * random(), |(start, range)| {
                start + range * random()
            });
        let respeak = chosen
            .params
            .respeak_delay
            .map_or(0., |(start, range)| start + range * random());
        self.semaphore = Some((speaker.id, now + seconds + f64::from(delay)));
        let npc = self.npcs.entry(speaker.id).or_default();
        npc.speaking_until = now + seconds;
        // Who has said anything greets no more (OnStartSpeaking).
        npc.history.entry(HELLO.to_owned()).or_default();
        npc.history.insert(
            concept.to_owned(),
            (now + f64::from(respeak), chosen.params.speak_once),
        );
        let info = CONCEPTS.iter().find(|c| c.0 == concept && c.2 >= 0.);
        if let Some(&(_, _, min, max)) = info {
            // RandomFloat(min, max) (STARTCOMBAT's 30, 0 gives 0..30).
            self.concept_until.insert(
                concept.to_owned(),
                now + f64::from(min + (max - min) * random()),
            );
        }
        self.spoken += 1;
        Spoken {
            concept: concept.to_owned(),
            line,
            context: chosen.context,
        }
    }
    /// What an answer plays, and for how many seconds.
    fn line(&self, chosen: &Chosen, gender: &str) -> Result<(Line, f64), &'static str> {
        Ok(match chosen.kind {
            ResponseKind::Scene => {
                let path = scene_path(&chosen.value, gender);
                let data = self.scenes.get(&path).ok_or("no_scene")?.clone();
                let seconds = f64::from(data.stop_time());
                (Line::Scene { path, data }, seconds)
            }
            ResponseKind::Speak => (Line::Sound(chosen.value.clone()), SPEAK_SECONDS),
            ResponseKind::Sentence => {
                let sentence = chosen.value.trim_start_matches('!');
                (Line::Sound(format!("!{sentence}")), SPEAK_SECONDS)
            }
            _ => return Err("response_type"),
        })
    }
}

/// A rule's scene file for a speaker of `gender`.
fn scene_path(path: &str, gender: &str) -> String {
    path.replace("$gender", gender)
        .replace('\\', "/")
        .to_ascii_lowercase()
}

/// What an answer plays: a sound or sentence at the speaker, or a scene of his own.
#[derive(Clone, Debug)]
pub enum Line {
    Sound(String),
    Scene {
        path: String,
        data: Arc<ChoreoScene>,
    },
}

/// What the rules answer, not spoken yet.
pub struct Found {
    chosen: Chosen,
    line: Line,
    pub seconds: f64,
}

/// An answer about to be spoken.
#[derive(Clone, Debug)]
pub struct Spoken {
    pub concept: String,
    pub line: Line,
    /// The context it leaves, and whether the whole world gets it (applycontext).
    pub context: Option<(String, bool)>,
}

#[cfg(test)]
impl AllySpeech {
    /// Rules of a test, and its scenes with one line of a second each.
    pub(crate) fn with_rules(rules: &str, scenes: &[&str]) -> Self {
        let one_line = || {
            let mut scene = ChoreoScene::of_gesture("npc_citizen.ow01");
            scene.events[0].kind = EventType::Speak;
            scene.events[0].end = Some(1.);
            Arc::new(scene)
        };
        Self {
            talker: Some(Talker::load("r", &|_| Some(rules.to_owned()))),
            scenes: (scenes.iter())
                .map(|path| ((*path).to_owned(), one_line()))
                .collect(),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn speech() -> AllySpeech {
        let rules = r#"
criterion "IsCitizen" "classname" "npc_citizen" "required"
criterion "ConceptTalkWound" "Concept" "TLK_WOUND" required
criterion "ConceptStartCombat" "Concept" "TLK_STARTCOMBAT" required
response CitizenWound
{
	scene "scenes/npc/$gender01/ow01.vcd"
}
response CitizenStartCombat speakonce speak "npc_citizen.headsup01"
rule CitizenWound
{
	criteria IsCitizen ConceptTalkWound
	response CitizenWound
}
rule CitizenStartCombat
{
	criteria IsCitizen ConceptStartCombat
	response CitizenStartCombat
}
"#;
        AllySpeech::with_rules(rules, &["scenes/npc/female01/ow01.vcd"])
    }
    fn sound(answer: Result<Spoken, &'static str>) -> Result<String, &'static str> {
        answer.map(|spoken| match spoken.line {
            Line::Sound(sound) => sound,
            Line::Scene { path, .. } => path,
        })
    }
    fn speaker(id: usize, now: f64, distance: f32) -> Speaker<'static> {
        Speaker {
            id,
            classname: "npc_citizen",
            name: "",
            health: 30.,
            max_health: 40.,
            npc_state: "Combat".into(),
            enemy: Some("npc_combine_s"),
            weapon: Some("weapon_smg1".into()),
            distance_to_player: distance,
            sees_player: true,
            seen_by_player: true,
            map: "d1_trainstation_02",
            gender: "female",
            gagged: false,
            scripted: false,
            in_scene: false,
            words_due: false,
            scene_speech: false,
            player_alive: true,
            facts: &[],
            now,
        }
    }
    #[test]
    fn allies_speak_through_the_rules_with_the_sdk_gates() {
        let mut s = speech();
        let mut r = || 0.5;
        // A female citizen's scene response is the scene of her gender.
        assert_eq!(
            sound(s.speak("TLK_WOUND", &speaker(1, 0., 300.), &mut r)),
            Ok("scenes/npc/female01/ow01.vcd".into())
        );
        // Another ally waits for the friendly talk semaphore (the 1 s scene plus the
        // default 2.8-3.2 s delay); too far never speaks.
        assert_eq!(
            sound(s.speak("TLK_WOUND", &speaker(2, 1., 300.), &mut r)),
            Err("semaphore")
        );
        assert_eq!(
            sound(s.speak("TLK_WOUND", &speaker(2, 10., 2000.), &mut r)),
            Err("far_from_player")
        );
        // STARTCOMBAT: a global 0..30 s concept delay, and speakonce for this speaker.
        assert_eq!(
            sound(s.speak("TLK_STARTCOMBAT", &speaker(2, 10., 300.), &mut r)),
            Ok("npc_citizen.headsup01".into())
        );
        assert_eq!(
            sound(s.speak("TLK_STARTCOMBAT", &speaker(3, 20., 300.), &mut r)),
            Err("concept_delay")
        );
        assert_eq!(
            sound(s.speak("TLK_STARTCOMBAT", &speaker(2, 100., 300.), &mut r)),
            Err("respeak")
        );
        assert!(s
            .speak("TLK_STARTCOMBAT", &speaker(3, 100., 300.), &mut r)
            .is_ok());
        // GatherEnemyConditions' 30 s rule and schedule starts.
        assert!(s.start_combat(4, true, true, 0.));
        assert!(!s.start_combat(4, true, true, 10.));
        assert!(s.start_combat(4, false, true, 50.));
        assert!(s.schedule_started(4, Some("SCHED_HIDE_AND_RELOAD")));
        assert!(!s.schedule_started(4, Some("SCHED_HIDE_AND_RELOAD")));
        assert_eq!(s.spoken, 3);
    }

    const USED: &str = r#"
criterion "Use" "Concept" "TLK_USE" required
criterion "Hello" "Concept" "TLK_HELLO" required
criterion "Idle" "Concept" "TLK_IDLE" required
criterion "Hit" "Concept" "TLK_PLYR_PHYSATK" required
criterion "Queue" "customs_queue" "1" required
criterion "Coast" "map" "d2_coast_03" required
criterion "Odessa" "name" "odessa" required
response Queue
{
	scene "scenes/trainyard/$gender01/queue.vcd"
}
response Hello
{
	speak "hello"
}
response Idle
{
	speak "idle"
}
response Coast
{
	speak "coast"
}
response Hit respeakdelay 60 speak "hit"
rule Queue
{
	criteria Use Queue
	applycontext "used:1"
	response Queue
}
rule Hello
{
	criteria Hello
	response Hello
}
rule Idle
{
	criteria Idle
	response Idle
}
rule Hit
{
	criteria Hit
	response Hit
}
rule Coast
{
	criteria Idle Coast
	response Coast
}
rule Odessa
{
	criteria Idle Odessa
	response Coast
}
"#;

    #[test]
    fn who_is_used_answers_with_his_context_or_greets_and_chats() {
        let mut s = AllySpeech::with_rules(USED, &["scenes/trainyard/female01/queue.vcd"]);
        let mut r = || 0.5;
        let facts = [("customs_queue".to_owned(), "1".to_owned())];
        let mut queueing = speaker(1, 0., 60.);
        queueing.facts = &facts;
        let first = s.answer_use(&queueing, &mut r).unwrap();
        assert_eq!(first.concept, "TLK_USE");
        assert_eq!(first.context, Some(("used:1".to_owned(), false)));
        assert!(
            matches!(first.line, Line::Scene { path, .. } if path.ends_with("female01/queue.vcd"))
        );
        // Not while he speaks; another answers although this one still holds the semaphore.
        queueing.now = 0.5;
        assert_eq!(sound(s.answer_use(&queueing, &mut r)), Err("speaking"));
        assert_eq!(
            sound(s.answer("TLK_PLYR_PHYSATK", &speaker(2, 1., 60.), &mut r)),
            Err("semaphore")
        );
        let greeting = s.answer_use(&speaker(2, 1., 60.), &mut r).unwrap();
        assert_eq!(greeting.concept, "TLK_HELLO");
        assert_eq!(
            sound(s.answer_use(&speaker(2, 10., 60.), &mut r)),
            Ok("idle".into())
        );
        // A line of his scene is still to come, or a script has him.
        let mut busy = speaker(2, 20., 60.);
        busy.words_due = true;
        assert_eq!(sound(s.answer_use(&busy, &mut r)), Err("in_scene"));
        busy.scripted = true;
        assert_eq!(sound(s.answer_use(&busy, &mut r)), Err("scripted"));
        // Barney and Alyx have nothing to say but what the rules answer to the use itself.
        let barney = speaker(3, 30., 60.);
        assert_eq!(sound(s.speak_when_used(&barney, &mut r)), Err("no_rule"));
        // IsOkToSpeakInResponseToPlayer does not ask for the concept's own delays.
        for now in [40., 50.] {
            let hit = s.answer("TLK_PLYR_PHYSATK", &speaker(3, now, 60.), &mut r);
            assert_eq!(sound(hit), Ok("hit".into()));
        }
    }

    #[test]
    fn a_map_loads_only_what_its_people_can_answer() {
        let entity = |keys: &[(&str, &str)]| modkit_core::Entity {
            properties: (keys.iter())
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        };
        let talker = Talker::load("r", &|_| Some(USED.to_owned()));
        let answers = |world: &modkit_core::World| -> Vec<String> {
            let all = AllySpeech::possible_responses(&talker, world);
            all.into_iter().map(|(_, value)| value).collect()
        };
        let mut world = modkit_core::World {
            name: "d1_trainstation_01".into(),
            entities: vec![entity(&[("classname", "npc_citizen")])],
            ..Default::default()
        };
        assert_eq!(answers(&world), ["hello", "hit", "idle"]);
        world.entities.push(entity(&[
            ("classname", "trigger_once"),
            ("OnTrigger", "man,AddContext,customs_queue:1,0,-1"),
        ]));
        assert_eq!(answers(&world).len(), 4, "the queue's scene too");
        world.name = "d2_coast_03".into();
        assert!(answers(&world).contains(&"coast".to_owned()));
    }
}
