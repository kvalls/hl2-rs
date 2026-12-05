# Retail differences

What the retail game does that HL2-RS does not, found by a sweep on 2026-11-30. Each item was
found by one read-only pass over HL2-RS code against the Source SDK and the installed game. A
second pass then tried to refute it by searching HL2-RS for an implementation. Items marked
**partial** survived that check only in part, and the "HL2-RS today" column says which part
exists. Content counts come from the installed `hl2/maps/*.bsp` entity lumps and VPK
directories (79 HL2 maps).

Scope and limits: this list compares code, files and two screenshots of one
d1_trainstation_02 plaza view. It is **not** a playthrough comparison. Episodic, Episode Two
and Lost Coast content was not counted, and multiplayer is out of scope. An item missing here
is not proven to match retail. Items already tracked elsewhere say where; the rest were not
named in the docs before this sweep.

## Tracking

This file is the backlog of retail differences. Every agent keeps it current:
- Before work on a retail difference, find its row (or add one in the matching section)
  and set Status to `in progress (<agent>, <date>)`.
- When the fix is verified and committed, set `done (<date>, MODLOG "<entry title>")` and
  correct the "HL2-RS today" text. Leave the row so later readers see what changed.
- Partly fixed: `partial (<date>): <what is left>`. Owner decided against it:
  `won't fix (owner, <date>)`.
- A new difference found while working on something else gets a new row with `open`.

## Reported in play on 2026-12-05

| Map | Report | Status |
| --- | --- | --- |
| `d1_canals_01` | The metal ladder on the red boxcar would not mount. Its paired `func_ladderendpoint` entities now create one climb line. | done (2026-12-05, MODLOG "Fix the Canals boxcar ladder and Station 03 reports") |
| `d1_trainstation_03` | The entrance's rear door and wall paint now appear through the frosted glass. Front-door wood masks the graffiti and the apartment's French doors occlude floor shadows. | done for the reported views (2026-12-05, MODLOG "Fix the Canals boxcar ladder and Station 03 reports") |
| `d1_trainstation_03` | The bath and toilet now respond to the flashlight independently of baked lighting. | done (2026-12-05, MODLOG "Fix the Canals boxcar ladder and Station 03 reports") |
| `d1_trainstation_03` | The Breencast screen now follows its TV body and disappears when the body is removed. | done (2026-12-05, MODLOG "Fix the Canals boxcar ladder and Station 03 reports") |

Done before this file existed (MODLOG 2026-11-30):
- translucent surfaces (the plaza's additive light-shaft models) cast flashlight shadows;
- static infodecals mirrored left to right on faces with mirrored texture axes.

## Port order by implementation effort

Ranked from the smallest changes to the largest integrations. This order accounts for
what HL2-RS already has and how much of the reference implementation can be reused.
The rows below still own feature status and verification. Ladders and sprint are already
implemented. The water and grass entries here cover their remaining work.

| Rank | Gap | First bounded change |
|---|---|---|
| 1 | HDR sky faces from `$hdrbasetexture` | Reuse the existing half-float VTF and HDR sky upload paths. Check the orange swirl in `ep1_background01`. |
| 2 | `env_lightglow` and remaining `env_sprite` presentation | Feed authored halo distance and size into the existing glow quads. Follow with upright and oriented sprites, blend modes and frame animation. |
| 3 | `trigger_push` and `trigger_teleport` | Add player handling to the existing brush-trigger path. Cover entities and physics bodies as a second slice. |
| 4 | Overlays on displacements | Project and clip to the raised terrain triangles using the existing overlay builder. |
| 5 | `$detail` textures | Wire a second tiled texture and the common blend modes into world materials, then cover model materials. |
| 6 | Remaining grass and foliage modes | Extend the current detail-sprite batches with fixed and fully facing cards, cross/tri shapes and sway. Spawn detail models through the static-prop path without collision. Detail lightstyles need separate work. |
| 7 | World fog, then 3D-sky fog | Share the authored range, density and directional blend across world materials. Add an independent sky-camera range and colour, then extend coverage to decals and effects. |
| 8 | Water movement and HEV oxygen | Add the ledge-exit trace first. Follow with water weapon restrictions, drowning and oxygen using the existing immersion, damage and suit-power state. Entry and exit sounds need their own checks. |
| 9 | Static-prop reflections and self-illumination masks | Reuse existing model cubemap selection for static props and add the separate emission mask. Check the Fresnel branch independently. |
| 10 | Stereo panning | Adapt left/right gain to the existing spatial mixer and verify moving voices and ambient loops. |
| 11 | Pickup history and wall chargers | Feed pickup events into the HUD history panel. Add charger use, transfer, sounds and gauge state using campaign rules. |
| 12 | Sparks, shooter debris and fire | Add `env_spark` and `env_shooter` through existing effects and gib paths. Follow with visible `env_fire` and its source logic. |
| 13 | Ropes and cables | Load linked anchors and render static sag first. Add wind sway and moving endpoints once that path is verified. |
| 14 | Model lighting, `$phong`, rim light and lightwarp | Add the material inputs in separate passes. Keep each variant opt-in and check character and viewmodel lighting. |
| 15 | Animated material proxies and terrain blends | Start with AnimatedTexture and TextureScroll. Follow with the other proxies and `$blendmodulatetexture` / `$bumpmap2`. |
| 16 | Steam, dust and smoke | Start with `env_steam`, dust emitters and `env_smokestack`. Map-wide smoke volumes and precipitation need further work. |
| 17 | Generic glass refraction, then breakable glass | Adapt scene-colour distortion from the water path. Handle material parameters, then add pane damage, collision changes and shards separately. |
| 18 | Baked static-prop vertex lighting and bumped world lightmaps | Port the VHV decode and vertex association as one slice. Keep directional lightmap decode and shading in another. |
| 19 | Underwater rendering and planar water reflections | Use the fog path for submerged views and the scene copy for the underwater overlay. Depth-aware shores and mirrored world/entity views need extra rendering and frame-time checks. |
| 20 | Campaign set-piece spawners | Start with the available `env_headcrabcanister` and `env_entity_maker` patterns. Fit them to campaign NPC spawning and entity I/O. |

`env_sun` needs its own disc, overlay and occlusion work. HDR bloom already runs, so any
bloom changes should come from a native scene comparison. General DSP and sound-mixer
behavior, full campaign vehicles, saves and entity transfer, squad AI, credits and
achievements still belong to their own backlog rows. Small local fixes such as the HUD
font scheme and existing command bindings are independent of this port order.

## HUD, GameUI and input (current scope)

| Difference | Retail | HL2-RS today | Content / tracked | Status |
|---|---|---|---|---|
| HUD and caption fonts come from the wrong scheme | The anniversary game reads `hl2_complete/resource/clientscheme.res`: `CloseCaption_Italic` is GorDIN, weight 600. | `hud/font.rs` reads `resource/ClientScheme.res` from the plain game search path, i.e. hl2's scheme (Tahoma, or Verdana Italic on macOS). Captions fall back to a substitute face, so italic captions are a slanted sans instead of retail's upright-looking GorDIN. Only the console uses the hl2_complete-aware scheme reader. | Every caption and HUD label; not tracked | open |
| No pickup history | `HudHistoryResource` shows fading weapon, ammo and item icons with counts on each pickup. | No element; only the ammo panel's own pulse. | Every pickup; README mentions "History ... panels" | open |
| Most Keyboard-page actions do nothing when bound | `kb_act.lst` actions run as console commands: `+zoom`, `phys_swap`, `impulse 50`, caption toggle, `jpeg`, `save quick` / `load quick`, `pause`, `+moveup`, `+klook`. | `input.rs` routes only use, reload, last weapon, weapon cycling, slots, attacks, movement, jump, duck, sprint, walk and `impulse 100`. The `screenshot` command exists but `jpeg` is not routed to it. | Options > Keyboard; not tracked | open |
| No suit zoom | `+zoom` with the suit; `HudZoom` darkens the edges. | Zoom only for the crossbow, env_zoom and view control. | Not tracked | open |
| No squad HUD or squad command | `HudSquadStatus` shows followers; `impulse 50` sends or recalls the player squad. | No player squad; `impulse` accepts 100 and 101 only. | `player_squad` in 8 maps; not tracked | open |
| No outro credits | `env_credits` `RollOutroCredits` scrolls `scripts/credits.txt` in `HudCredits`. | Only intro credits and the logo (`entities/inputs/env.rs` notes "RollOutroCredits is not in"). | d3_breen_01, credits; code comment only | open |
| No Geiger counter | `HudGeiger` clicks faster near radiation (`trigger_hurt` with DMG_RADIATION). | Radiation only reaches the damage indicator. | 8 maps; not tracked | open |
| Load/Save Game and Achievements are placeholders | Working dialogs, autosaves, quick saves and unlock popups. | Disabled placeholders; no save system. | Tracked in docs/gameui.md and README | open |
| Vehicle hints | `HudHintDisplay` shows code-driven jeep and airboat key hints. | Map-authored key hints and the code-driven ladder hint work. | Not tracked | open |
| Common console commands missing | `bind`/`unbind`/`unbindall`, `god`, `buddha`, `kill`, `cvarlist`, `changelevel`, `save`/`load`, `cl_drawhud`, `incrementvar`. | None registered; bindings come only from the Keyboard page and config. | README: "the full Source command registry" | open |
| `env_message` sound (**partial**) | `messagesound` plays with the message. | Not played. No installed HL2, Episode One or Episode Two map sets it, so normal play never shows it. | Code comment only | open |
| Aim assist (**partial**) | On Easy and Normal, weapons fire along `GetAutoaimVector`; the reticle is not normally shown on PC. | `m_autoaim_*` / `sk_autoaim_*` are stored only; shots go straight. | Tracked in docs/gameui.md and STATUS | open |
| Gamepad input and rumble | The Gamepad options page (`optionssubgamepad.res`) sets `sc_sensitivity_scale`, `sc_autoaim_mode` and `hud_weaponui_gamepad`, and play works with a gamepad. Weapons, vehicles and screen shakes rumble the controller (Source SDK `game/shared/rumble_shared.h`, `RumbleEffect` calls in `game/server/hl2/`), scaled by the client cvar `cl_rumblescale`. | No gamepad input: the Gamepad page stores its settings with no effect, and shakes do not rumble (`screen_shake.rs` module header). | docs/gameui.md Gamepad page; not tracked as a difference | open |

## World rendering

The [retail world fidelity plan](DESIGN.md#retail-world-fidelity-2026-12-05) gives the
implementation order and scene checks for these rendering and traversal gaps.

| Difference | Retail | HL2-RS today | Content / tracked | Status |
|---|---|---|---|---|
| Detail props (grass, weeds) (**partial**) | Camera-facing sprites from the `dprp` game lump with the worldspawn `detailmaterial`, distance-faded. The plaza's fenced park shows grass. | Upright sprite records render from the authored atlas with baked lighting and per-view distance fading. Plaza and coast captures show grass and weeds. Model records, fixed and fully aligned sprites, cross/tri shapes, sway and lightstyles remain open. | 78 of 79 maps; d1_trainstation_02 has 3,622 upright records. MODLOG "Render authored upright grass and detail sprites" | partial (2026-12-05): remaining detail modes and native comparison |
| Map fog | `env_fog_controller` fog on world and models; `sky_camera` fog on the 3D sky. d1_trainstation_02: colour 223 216 173, start 512, end 20000. | None; only monitor cameras read fog keys, for their far plane. | 69 of 79 maps; README. Episodic too: ep1_background01 `fog` 22 21 32, 500-6000, and `sky_camera` fog 222 169 69 / 72 80 98 (fogblend 1), 10000-100000 at scale 16 | open |
| Water (**partial**) | `Water` shader: reflection and refraction targets, scrolling normal map, underwater fog, `water_lod_control`. | World surfaces use animated normal maps, cubemap reflections, and opaque scene refraction on eligible materials. Water Detail switches between Simple and refractive tiers. Planar world/entity reflections, depth-aware shores, underwater fog and overlay remain open. | 42-43 VMTs, 29 maps (canals, coast) | partial (2026-12-05) |
| Swimming and water contents (**partial**) | Entering water changes movement, breathing, water jumps and weapon behavior according to immersion. | BSP water and slime classify feet, waist and eye immersion. Waist-depth swimming uses drag, pitched movement, idle sinking and Jump to rise. Water jumps over ledges, drowning and weapon behavior remain open. | Canals and Highway 17 maps | partial (2026-12-05) |
| Ropes and cables | `keyframe_rope` / `move_rope` draw sagging, wind-swayed `Cable` splines. | Not drawn. | 1,704 + 714 entities in 67 maps (46 on d1_trainstation_02); README as a physics leftover | open |
| Bumped diffuse lighting | Bumped lightmaps (three basis directions) on world brushes; per-pixel bump on models. | `$bumpmap` only bends the world envmap; only the first of the four bumped lightmaps is used. | README | open |
| `$detail` textures | A tiled detail layer at `$detailscale` over the base (`$detailblendmode`). | Ignored. | About 1,056 VMTs; not tracked. Episode One model materials use it too: `models/props_combine/combine_innerwall001` (`detail/metal_detail_01`) and `models/props_debris/concretefloor013a` (`detail/noise_detail_01`), both in the ep1_background01 menu view | open |
| `$phong`, `$rimlight`, `$lightwarptexture` | Specular and rim light on characters and viewmodels. | Not implemented. | 76 VMTs; features.md "bump/specular ... absent" | open |
| Material proxies | AnimatedTexture flipbooks, Sine, TextureScroll, GaussianNoise and TextureTransform on any material. | Only bounded cases: monitors, the PlayerProximity chain, sky TextureTransform, beam alpha. | README: "many material proxies" | open |
| Refraction (**partial**) | `Refract` distorts the scene behind glass, the Combine shield and lenses: the frame read at a normal-map offset scaled by its alpha and `$refractamount`, optional `$bluramount` box blur, `$refracttint` times twice the optional `$refracttinttexture`, plus an `$envmap` reflection masked by the normal alpha (Source SDK `materialsystem/stdshaders/refract_ps2x.fxc`). | `Refract` materials with a `$normalmap` sample Bevy's transmission copy at that offset, with the 4-tap blur, the tint, the doubled tint texture (Combine shields, stasis fields, Breen's teleporter globe, the generator tube), the `$bumptransform` TextureScroll and the masked, bent envmap. Not yet covered: animated normal-map frames (`$bumpframe` from AnimatedTexture), `$normalmap2`, `$vertexcolormodulate`, `$masked`, `$fadeoutonsilhouette`; the envmap mask does not scroll. Depth writes follow `$nowritez`. The copy includes surface decals, projected shadows and blended map surfaces sorted behind glass. Other refracting layers and late transparent effects are still absent. Cost: docs/performance.md "Refract glass", backlog O55. | d1_trainstation_03 and d3_c17_05 doors; Combine barricades in about 20 maps | partial (2026-12-05) |
| Window imposters | `WindowImposter` (Source SDK `materialsystem/stdshaders/windowimposter_dx90.cpp`): a face behind window glass draws its baked cubemap along the eye-to-vertex ray, a fake room seen through the window (34 on d1_trainstation_03). | The same cube lookup at the cubemap scale cap, alpha 1, with the map's patched `$envmap`. An unpatched `env_cubemap` draws black. Vertex modulation colour and fog are not applied. | d1_trainstation_03 apartments, ep1_citadel_03 | done (2026-12-05) |
| Overlays on displacements | `info_overlay` fragments are also built on displacements (road marks, dirt on terrain). | Brush faces only (`source-assets` overlays module). | features.md | open |
| Model envmaps and lighting (**partial**) | VertexLitGeneric and brush-entity `$envmap`; the plaza's Combine wall reads darker and higher-contrast with a green door light. | Models use the ambient cube and up to four lights (implemented). Entity, weapon and NPC-weapon models reflect their nearest `env_cubemap`; static props never reflect, e.g. ep1_background01's `combine_innerwall001` walls. The plaza wall is lighter and flatter, and the green light's source was not found. | README | open |
| Sun and light glows | `env_sun` sun disc and overlay; `env_lightglow` halos. | Neither class. d1_trainstation_02 has an `env_sun`. | Not tracked | open |
| Smoke, steam, dust | `func_smokevolume`, `env_steam`, `env_smokestack`, `func_dustmotes`, `func_dustcloud`. | None. | env_steam 70 in 16 maps, env_smokestack 25 in 9, func_smokevolume 102 in 35; episodic func_smokevolume about 42 in 11 maps (entity text scan). ep1_background01's `smoke` volume (Color1 227 228 205, density .15, 800-unit particles) matches the grey haze around the Citadel in the owner's retail menu capture (attribution not tested); README lists fire only | open |
| Sparks and splashes | `env_spark` showers with sound, `env_splash`, `env_shooter` debris. | None as map entities; weapon and NPC sparks exist. | env_spark 269 in 42 maps; not tracked | open |
| Map-authored env_sprite materials (**partial**) | Any sprite named by `model`. | Map loading resolves authored materials for modes 3, 5 and 9, including sprites initially hidden. Verified assets include glow02, glow03 and light_glow01. Opaque/blended modes, frame animation, glow proxy size and HDR scale remain open. | MODLOG "Map-authored glow and additive sprite materials" | partial (2026-12-05): remaining sprite modes and presentation |
| Sprite orientation | `$spriteorientation`: vp_parallel, parallel_upright, oriented. | All sprites face the view. | Not tracked | open |
| WorldVertexTransition extras (**partial**) | `$blendmodulatetexture`, `$bumpmap2`. | Two-base vertex-alpha blend works; these are missing. | STATUS | open |
| `$selfillummask`, `$selfillumfresnel` (**partial**) | Separate mask texture and Fresnel ranges on VertexLitGeneric. | `$selfillum` with base-alpha mask works; these modes are unsupported. | 5 VMTs; code comment | open |
| Eyes and teeth | EyeRefract cornea, AO and parallax; `Teeth` darkens with mouth direction. | EyeRefract uses its Eyes_dx8 fallback; no Teeth shader. | AGENTS runtime invariants (EyeRefract) | open |
| HDR sky faces from `$hdrbasetexture` | `Sky_HDR_DX9` samples the uncompressed RGBA16161616F `$hdrbasetexture` when no `$hdrcompressedtexture` is set (Source SDK `materialsystem/stdshaders/sky_hdr_dx9.cpp`). ep1_background01's `sky_ep01_00_hdr` swirl core is orange: brightest 1% of the up face is linear (0.47, 0.08, 0.01). | Only `$hdrcompressedtexture` (RGBS) is read (`source-assets` sky module), so these skies draw their 8-bit `$basetexture` faces in HDR. That core is near pure red (0.35, 0.02, 0.01), and the ep1 menu swirl shows deep red with banding. | hl2 `sky_day01_09_hdr`, `sky_day02_09_hdr`, `sky_day03_05_hdr` (27 of 79 maps); episodic `sky_ep01_00_hdr` (3 maps), ep2 `sky_ep02_07` (2), lostcoast `sky_lostcoast_hdr` (4); not tracked | open |
| Static prop baked vertex lighting | Maps with LUMP_MAP_FLAGS `LVLFLAGS_BAKED_STATIC_PROP_LIGHTING_NONHDR` (Source SDK `public/bspfile.h`) carry `sp_<n>.vhv` per-vertex colours in the pakfile, with shadows and bounced light (Source SDK `utils/vrad/vradstaticprops.cpp`). Props flagged `STATIC_PROP_USE_LIGHTING_ORIGIN` light from their stored origin. In ep1_background01 the overhead floor slabs average about (6, 5, 9) of 255 and the sunlit Combine walls reach about (143, 137, 127). | `.vhv` files are not read. Each static prop takes one light-cache sample (leaf ambient cube plus up to four lights) and is shaded per vertex by normal; the record's flags and lighting origin are not parsed. In the ep1 menu the slabs read grey-purple (sky ambient 75 73 114) and the walls flat. | ep1_background01 (35 of 35 props); other maps not counted; DESIGN 8a(2) | open |
| `Modulate` shader | `Modulate` multiplies the frame by the texture (`$mod2x`: twice the texture, toward grey by alpha), without tonemap scale (Source SDK `materialsystem/stdshaders/modulate_dx9.cpp`). | Only `DecalModulate` multiplies; `Modulate` materials draw as lit alpha-blended surfaces. Effect on ep1_background01's 3D-sky Citadel cloud (`models/props_combine/cit_cloud003`) **not tested**. | ep1_background01 `combine_citadelcloud001a`; other content not counted; not tracked | open |
| UnlitGeneric static props take prop lighting (**unverified**) | UnlitGeneric surfaces draw their texture unlit. | Static-prop vertices get the light-cache colour on every surface, and the world shader multiplies it into UnlitGeneric surfaces too. Inferred from code; on-screen effect **not tested**. Candidate: ep1_background01's 3D-sky Citadel `models/props_combine/citadeldestroyed001_sheet`. | Not counted; not tracked | open |
| Precipitation | `func_precipitation` rain, snow and ash (`preciptype`) inside its brush volume (Source SDK `game/client/c_effects.cpp`). | Not implemented. | ep1_background01 has ash (`preciptype` 2) around the menu camera, not visible in the owner's retail capture; other maps not counted; not tracked | open |
| Render effects on brush and model entities | `renderfx` pulse, strobe and fade modes animate an entity's alpha. | Only `rendercolor` and `renderamt` are applied; `renderfx` is read for `env_sprite` only. ep1_background01's 3D-sky glow brush uses renderfx 2 (pulse); visual effect **not tested**. | Not counted; not tracked | open |

## Map entities and set pieces

| Difference | Retail | HL2-RS today | Content / tracked | Status |
|---|---|---|---|---|
| Wall chargers | `item_suitcharger` / `item_healthcharger` give armor or health on use, with sounds and a gauge. | No model and no handler. | item_suitcharger 33 in 23 maps; not tracked | open |
| Crates and resupply | `item_item_crate` breaks into its items; `item_ammo_crate` opens on use; `item_dynamic_resupply` tops up by need. | None. | item_dynamic_resupply 444 in 43 maps, item_ammo_crate 24 in 18; not tracked | open |
| Vehicles | Airboat, jeep, prisoner pod, APC. | None. | Airboat 10 maps, jeep 10, pod 4; README | open |
| Player ladders | `func_useableladder` and `info_ladder_dismount`, brush contact ladders, ladder sounds and the Use-only hint. | Authored climb lines, paired legacy endpoints and brush ladders support climbing and jump-off. Authored lines also support Use, dismount nodes and entity I/O. Mount and alternating step sounds use the installed sound scripts. `sv_ladder_useonly` gates the localized binding hint. | MODLOG "Complete player ladder sounds, hints and brush movement" | done (2026-12-05, MODLOG "Complete player ladder sounds, hints and brush movement") |
| Saves | `trigger_autosave`, `logic_autosave`, quick save/load, `player_loadsaved`; death reloads the last save. | No save system; death restarts the map. | trigger_autosave 131 in 40 maps; README | open |
| Level transitions | `trigger_transition` carries entities in the volume (companions, props) with saved state. | Landmark, inventory and global state carry; entities in the volume do not. | trigger_transition 119 in 51 maps; README, STATUS | open |
| Breakable glass | `func_breakable_surf` cracks and shatters progressively. | Not handled. | Not tracked | open |
| Mounted guns | `func_tank` family, manned by the player or NPCs. | None. | func_tank 31 in 11 maps; not tracked | open |
| Push, teleport and hazard triggers (**partial**) | `trigger_push` pushes, `trigger_teleport` moves to its destination, `trigger_waterydeath` leeches, `trigger_weapon_strip`. | Generic touch outputs fire; none of the class behavior. `point_teleport` works. | push 51 in 23 maps, teleport 38 in 9; not tracked | open |
| Fire | `env_fire`, `env_firesource`: flames that damage and ignite. | Burning props only, with no flames shown. | env_fire 450 in 35 maps; README "fire" | open |
| Set-piece spawners | `env_headcrabcanister`, `env_entity_maker`, `npc_launcher`. | None. | canister 27 in 6 maps, entity_maker 70 in 30; not tracked | open |
| Combine effects | `env_ar2explosion`, `env_citadel_energy_core`, `func_combine_ball_spawner`, `point_hurt`. | None. | Not tracked | open |
| Ally and AI coordinators | `ai_goal_follow`, `ai_goal_lead`, `ai_goal_standoff`, `ai_battle_line`, `ai_ally_manager`, `ai_speechfilter`, `ai_sound`, `logic_compare`. | Inputs dropped; actbusy, assault and police goals exist. | README "most other NPC classes" | open |
| Achievements | `logic_achievement` and code events. | None. | 83 in 50 maps; docs/gameui.md placeholders | open |
| Speed and client commands | `player_speedmod`, `point_clientcommand`. | None. | 2 and 4 entities; not tracked | open |

## Audio

| Difference | Retail | HL2-RS today | Content / tracked | Status |
|---|---|---|---|---|
| Stereo panning | Positioned sounds pan by facing across the speaker layout. | Mono voices play equally in both ears; distance gain only. | README | open |
| DSP room effects | Soundscape `dsp` presets from `scripts/dsp_presets.txt`, scaled by `dsp_volume`; explosion ear ringing. | No DSP stage. | README, DESIGN 12d | open |
| Loudspeaker speech (**partial**) | `env_microphone` replays heard sounds at its speaker with `speaker_dsp_preset`, so Breencasts come from the speakers. | Microphones only widen caption range; scene speech plays unpositioned at full volume everywhere. | features.md describes captions only | open |
| Sound mixer | `scripts/soundmixers.txt` group gains (Default_Mix: Player_Suit 0.56, Weapons 0.79, Music 0.81, All 0.72 ...). | Not applied, so relative loudness differs. | DESIGN 12d | open |
| `ambient_generic` dynamics | Volume, Pitch, FadeIn and FadeOut inputs; spin-up/down, fade and LFO presets. | Only PlaySound, StopSound, ToggleSound. | DESIGN 12d | open |
| HEV out-of-ammo voice | `HEV_AMO0` when any weapon runs dry. | Crossbow only. | Not tracked | open |
| Physics scrape sounds | Per-material `scraperough` / `scrapesmooth` while sliding. | Impact and break sounds only. | STATUS (VPhysics) | open |
| Player sounds (**partial**) | `HL2Player.UseDeny`, `SprintStart`, `SprintNoPower`. | Sprint plays the installed start and low-power cues. Use-denied audio remains open. | HUD and player audio | partial (2026-12-05) |
| Occlusion | Sounds behind walls are attenuated. | Distance gain only. | DESIGN 12d | open |
| Water steps (**partial**) | Wade and swim sounds depend on immersion. | Feet-depth steps use the water surface and waist-depth strokes play the owned `Player.Swim` cue. Exact wade cadence and entry/exit splashes remain open. | Canals | partial (2026-12-05) |
| Sentence captions | HEV and NPC sentences are captioned (about 160 keys in `closecaption_english.txt`). | Sentences are never captioned; word time compression plays uncompressed. | features.md | open |

## Player systems

| Difference | Retail | HL2-RS today | Content / tracked | Status |
|---|---|---|---|---|
| Stair view smoothing | `CBasePlayer::SmoothViewOnStairs` (Source SDK `game/shared/baseplayer_shared.cpp`) eases the eye height over each step at 150 units a second, at most one 18-unit step behind, while the player stands on `MOVETYPE_NONE` ground (not physics props or moving brush entities) with an unchanged view offset; the cvar `smoothstairs` (default 1) turns it off. | The same rule (`modkit_core::step_smoothing`) eases the drawn eye per frame. Smoothing applies when the ground ray under the feet hits world brushes or static props; physics props, doors, trains and `func_brush` count as moving ground. `smoothstairs` is a console cvar. **Not tested** by eye in play. | Every stair, curb and static step | done (2026-12-05) |
| NPC step-ups | Ground NPCs move once per 0.1 s think; step simulation (`sv_teststepsimulation`, Source SDK `game/server/physics_main.cpp`) spreads each think's move, step-ups included, over the ticks to the next think, so a step rises over about 0.1 s. | NPCs move every tick, so a step-up lands within one 15 ms tick. Their drawn height now trails it at one step per 0.1 s think (180 units a second, at most one step behind). Flying classes, ragdolls and larger moves (falls, teleports) are drawn at their real height. **Not tested** by eye in play. | Every walking NPC on stairs and curbs | done (2026-12-05) |
| Sprint and aux power | Sprint needs the suit, drains aux power and is blocked underwater or crouched. | Sprint shares HEV power with the legacy flashlight. Movement drains 12.5% per second, and starting requires at least 10%. Exhaustion requires releasing and pressing Sprint again after recharge. | docs/gameui.md §23f | implemented (2026-12-05) |

## NPC animation

| Difference | Retail | HL2-RS today | Content / tracked | Status |
|---|---|---|---|---|
| Sideways and backward legs | `CAI_Motor::MoveFacing` sets `move_yaw` to the path angle from the body; every human, Combine and metrocop walk/run is a 9-way `move_yaw` blend, so the legs step sideways or backward while the body aims. `CAI_BlendedMotor` recomputes the ground speed from the posed blend each step. | The base sequence is sampled through its blend grid with the actor's pose parameters, and the plain and aiming walk/run travel at the authored directional ground speed. | Every moving humanoid; most visible in move and shoot | done (2026-12-04, MODLOG "NPC legs follow move_yaw and directional ground speed") |
| Facing without a `move_yaw` blend | When the current sequence has no `move_yaw` pose parameter, the body faces the path (minus the sequence's own move yaw) and facing targets are ignored. | Facing targets turn the body for any sequence and `move_yaw` is written anyway. Fast zombie `Run`, classic zombie `FireWalk` and Combine `WalkMarch_all` have no blend; none of those classes gets a facing target today, so it shows only as turn lag. | Not tracked | open |
| Turn rate per class | `MaxYawSpeed` per class and activity. | Keyed on the sequence names `run_all` (150°/s) and `walk_all` (250°/s) with metropolice values; every other clip turns at 450°/s. | `entities/choreography/movement.rs` comment | open |
| Weighted walk/run choice | `SelectWeightedSequence` picks among weighted sequences of one activity (the classic zombie's `walk` … `walk4`). | The first sequence of the activity always plays. | Not tracked | open |
| Blended-motor playback easing | `SetMoveScriptAnim` eases the playback rate and an idle layer's weight with speed. | Not modeled. | Not tracked | open |
| Standing turn toward a new enemy | `CAI_Motor::UpdateYaw` turns at `MaxYawSpeed` x 10 degrees a second, a step per think (0.1 s); the client draws NPCs `cl_interp` (0.1 s) back, so each step is spread over 0.1 s (Source SDK `game/server/ai_motor.cpp`, `game/client/c_baseentity.cpp`). | The think sets the turn (`Scene::ai_turn`) and the body turns every tick at the same rate. NPCs are drawn one tick back, blended with their sequence time. | Every standing NPC that faces an enemy | done (2026-12-05, MODLOG "NPC standing turns every tick") |
| Gun aim pose (`aim_yaw`, `aim_pitch`) | `CAI_BaseNPC::SetAim` / `RelaxAim` (`bits_CAP_AIM_GUN`): `aim_pitch` approaches the enemy 20 degrees and 0.8 of the rest per think, `aim_yaw` jumps to the enemy, both relax 3 and 2 degrees a think without one; the arms point the gun inside the body's turn (Source SDK `game/server/ai_basenpc.cpp`). | `Scene::aim_gun` after each think of `npc_combine_s` and non-efficient companions and cops: SetAim against the enemy's last known position and body target from the gun (55 above the feet), RelaxAim without one, clamped to the model's ranges; the yaw is taken against the body after this think's turn step. Each think's value is drawn over 0.1 s, linearly per tick, in place of client interpolation, at tick time while bodies are drawn a tick back. Base sequences now add their autolayers (the aim delta `aim_stand_delta_all`). Left: `CNPC_PlayerCompanion::AimGun` without an enemy (aim targets, agitated aim-down; companions only relax), `m_flInteractionYaw`. | Combine, metropolice, citizens; `entities/gun_aim.rs` | partial (2026-12-04): companion aim targets and agitated aim-down, `m_flInteractionYaw`; not checked by eye in a fight |
| Foot IK | The client runs inverse kinematics (`CIKContext`, Source SDK `game/client/c_baseanimating.cpp`) from a model's IK chains and sequence IK rules, planting feet on slopes and stairs. | No IK. Whether the installed models carry IK chains or rules is not checked. | Not tracked | open |

## Viewmodel animation

| Difference | Retail | HL2-RS today | Content / tracked | Status |
|---|---|---|---|---|
| Weighted swing variants | `SendWeaponAnim` resolves an activity with `SelectWeightedSequence`, re-rolled per send: the crowbar plays one of `hitcenter1`–`3` on a hit and `misscenter1`/`2` on a miss (Source SDK `game/server/basebludgeonweapon.cpp` Swing). | Swings and dry fire are sent as activities with a weighted draw on a viewmodel stream of their own; every variant is loaded. A hit on a refusing friend also plays a hit swing. | Crowbar | done (2026-12-04, MODLOG "Weighted viewmodel sequences: crowbar swings and dry fire") |
| Pistol and .357 dry fire | Pistol sends ACT_VM_DRYFIRE (`fireempty`) and waits for it; the .357 only clicks, 0.15 s apart (`weapon_pistol.cpp`, `weapon_357.cpp`). | As retail. | Pistol, .357 | done (2026-12-04, same MODLOG entry) |
| Lowered weapon posture | `CHL2_Player::UpdateWeaponPosture` lowers the weapon while aiming at a liked, non-combat NPC; `friendly_encounter` and `logic_playerproxy` LowerWeapon do too. Weapons reach ACT_VM_IDLE_LOWERED through the model's transition sequences. | Only the RPG's out-of-ammo lowering; no sequence transition graph is parsed, so `up_to_down` / `down_to_up` and the lowered idles of seven weapons never play. | Pistol, .357, SMG, AR2, shotgun, crossbow, RPG; not tracked | open |
| Pistol empty idle and draw (**unverified**) | The SDK never sends `idle01empty`, `drawempty` or ACT_VM_IDLE_EMPTY. | Plays `idle01empty` and `drawempty` with an empty clip. Retail behaviour not observed; keep until a retail check. | Pistol | open |
| Holster sequences | ACT_VM_HOLSTER plays on holster-only paths; a normal switch replaces it at once with the draw. | Not loaded; switches match. | Low value | open |

## Main menu

| Difference | Retail | HL2-RS today | Content / tracked | Status |
|---|---|---|---|---|
| Title row on a main menu without subtitle | The owner's 16:10 retail capture of the hl2_complete main menu puts the title cell at `Main.Title2.Y` (172); the in-game pause menu keeps `Main.Title1.Y` (145). The mechanism is not found in the installed files; episode main menus (with a subtitle) and 16:9 main menus were not captured for this check. | The main menu of a game without a subtitle draws the title on the Title2 row; the pause menu and subtitled menus are unchanged. | hl2_complete, hl2 | done (2026-12-04, MODLOG "Main menu title on the subtitle row") |
