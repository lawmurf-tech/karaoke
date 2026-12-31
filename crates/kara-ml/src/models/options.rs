//! What this computer can run: the presets, and for every task the models to choose from, each with
//! the reason if it cannot. The settings page offers nothing else, and the server refuses it.

use super::{EngineKind, Manifest, ModelSpec};
use kara_core::{
    HardwareInfo, ModelBlock, ModelChoice, ModelOptions, ModelPreset, ModelSettings, ModelTier,
    PresetId, SpeedBasis,
};
use std::collections::BTreeMap;

/// A task starts when its model and the reserve of the worker fit into what is free. Desktops hold
/// at least this much, so with less room than that it would wait forever.
const DESKTOP_VRAM_MB: u32 = 300;
const SYSTEM_RAM_MB: u32 = 2_500;
/// What a card has to have beside the memory that a model needs.
const BESIDE_MB: u32 = crate::worker::RESERVE_MB + DESKTOP_VRAM_MB;
/// 5.5 GB: the largest batches of the largest models fit.
const MOST_MB: u32 = 5_632;

pub const PRESETS: [PresetId; 5] =
    [PresetId::Fastest, PresetId::Faster, PresetId::Balanced, PresetId::Fine, PresetId::Best];

/// Memory of the GPU that the worker can use.
fn gpu_mb(hw: &HardwareInfo) -> Option<u32> {
    hw.gpus.iter().filter(|g| g.cuda || g.mps).map(|g| g.vram_total_mb).max()
}
/// Whether the GPU does the work. A small or old card is no help.
pub(crate) fn on_gpu(hw: &HardwareInfo) -> bool {
    gpu_mb(hw).is_some_and(|mb| mb >= crate::hardware::MIN_GPU_MB)
}
/// Whether separation works in pieces of 8 seconds.
pub(crate) fn short_pieces(s: &ModelSettings) -> bool {
    s.short_pieces || s.tier == ModelTier::Standard
}

impl Manifest {
    /// Why `m` cannot run here, or `None`.
    pub fn block(&self, m: &ModelSpec, hw: &HardwareInfo) -> Option<ModelBlock> {
        self.block_within(m, hw, None)
    }
    /// The same if the models may only have `limit` MB of the graphics memory.
    fn block_within(
        &self,
        m: &ModelSpec,
        hw: &HardwareInfo,
        limit: Option<u32>,
    ) -> Option<ModelBlock> {
        if m.files.is_empty() {
            return Some(ModelBlock::Platform);
        }
        // The worker without a graphics card would take hours, which is what the native engine is
        // for.
        if m.engine() == EngineKind::Worker {
            let Some(have) = gpu_mb(hw) else {
                let old = hw.gpus.iter().any(|g| g.old);
                return Some(if old { ModelBlock::OldGpu } else { ModelBlock::NoGpu });
            };
            let need = m.vram_to_start() + BESIDE_MB;
            let have = limit.map_or(have, |l| have.min(l.saturating_add(BESIDE_MB)));
            if m.vram_mb > 0 && need > have {
                return Some(ModelBlock::Vram { need_mb: need, have_mb: have });
            }
        }
        (hw.ram_mb > 0 && m.ram_mb + SYSTEM_RAM_MB > hw.ram_mb)
            .then_some(ModelBlock::Ram { need_mb: m.ram_mb + SYSTEM_RAM_MB, have_mb: hw.ram_mb })
    }
    /// The settings that a preset stands for on this computer. All of them tell the lead from the
    /// backing vocals: without that, the pitch of every chorus would follow the choir. They differ
    /// in the models.
    ///
    /// Up to `Balanced` the light recognisers are used, which fit on any card that is accepted.
    fn with_preset(&self, id: PresetId, gpu: bool, s: &ModelSettings) -> ModelSettings {
        let one = |id: &str| BTreeMap::from([("separation".to_string(), id.to_string())]);
        let light = || {
            let of = self.defaults.get("standard").into_iter().flatten();
            of.filter(|(t, _)| t.starts_with("asr."))
                .filter_map(|(t, m)| Some((t.clone(), m.clone()?)))
                .collect::<BTreeMap<_, _>>()
        };
        let (tier, overrides, short_pieces) = match (id, gpu) {
            (PresetId::Fastest, true) => (ModelTier::Standard, BTreeMap::new(), false),
            (PresetId::Fastest, false) => (ModelTier::Light, BTreeMap::new(), false),
            (PresetId::Faster, false) => {
                (ModelTier::Light, one("melband-roformer-kim-onnx"), false)
            }
            (PresetId::Faster, true) => {
                let mut o = light();
                o.extend(one("mel-roformer-kim"));
                (ModelTier::Max, o, true)
            }
            (PresetId::Balanced, _) => (ModelTier::Max, light(), true),
            (PresetId::Fine, _) => (ModelTier::Max, BTreeMap::new(), true),
            (PresetId::Best, _) => (ModelTier::Max, BTreeMap::new(), false),
        };
        ModelSettings { tier, overrides, short_pieces, split_backing: true, ..s.clone() }
    }
    fn heaviest<'a>(
        &'a self,
        s: &ModelSettings,
        hw: &HardwareInfo,
    ) -> (Option<ModelBlock>, u32, Vec<&'a ModelSpec>) {
        let all: Vec<&ModelSpec> = self.plan(s).iter().filter_map(|p| self.get(&p.id)).collect();
        // The title model moves to the processor when the card is full.
        let must = || all.iter().filter(|m| m.engine() != EngineKind::Llama);
        let slow = (s.tier == ModelTier::Light && (1..4).contains(&hw.threads))
            .then_some(ModelBlock::Threads { need: 4, have: hw.threads });
        (
            must().find_map(|m| self.block_within(m, hw, s.max_vram_mb)).or(slow),
            must().map(|m| m.vram_to_start()).max().unwrap_or(0),
            all,
        )
    }
    /// The models that can do `task` with the engine of this tier.
    fn able<'a>(&'a self, task: &'a str, tier: ModelTier) -> impl Iterator<Item = &'a ModelSpec> {
        let kind = if tier == ModelTier::Light { EngineKind::Native } else { EngineKind::Worker };
        self.models.iter().filter(move |m| m.engine() == kind && m.tasks.iter().any(|t| t == task))
    }

    pub fn options(&self, s: &ModelSettings, hw: &HardwareInfo) -> ModelOptions {
        let s = ModelSettings {
            tier: if s.tier == ModelTier::Auto { hw.recommended_tier } else { s.tier },
            ..s.clone()
        };
        let gpu = on_gpu(hw);
        let presets: Vec<ModelPreset> = PRESETS
            .into_iter()
            .map(|id| {
                let of = ModelSettings { max_vram_mb: None, ..self.with_preset(id, gpu, &s) };
                let (blocked, need_mb, all) = self.heaviest(&of, hw);
                ModelPreset {
                    id,
                    bytes: all.iter().map(|m| m.bytes() as f64).sum(),
                    need_mb,
                    steps: self.steps(&of).unwrap_or_default(),
                    tier: of.tier,
                    overrides: of.overrides,
                    split_backing: of.split_backing,
                    short_pieces: of.short_pieces,
                    blocked,
                    recommended: false,
                }
            })
            .collect();
        // The best one that runs with room to spare, except that a processor should not be kept
        // busy for minutes unasked.
        let best = if gpu {
            presets.iter().rposition(|p| {
                p.blocked.is_none()
                    && (!matches!(p.id, PresetId::Fine | PresetId::Best)
                        || hw.recommended_tier == ModelTier::Max)
            })
        } else {
            presets.iter().position(|p| p.blocked.is_none())
        };
        let presets: Vec<_> = presets
            .into_iter()
            .enumerate()
            .map(|(i, p)| ModelPreset { recommended: Some(i) == best, ..p })
            .collect();
        let current = PRESETS.into_iter().find(|id| {
            let p = self.with_preset(*id, gpu, &s);
            p.tier == s.tier
                && p.overrides == s.overrides
                && p.split_backing == s.split_backing
                && short_pieces(&p) == short_pieces(&s)
        });
        let plan = self.plan(&s);
        let mut choices: BTreeMap<String, Vec<ModelChoice>> = BTreeMap::new();
        for task in plan.iter().flat_map(|p| &p.tasks) {
            let v: Vec<ModelChoice> = self
                .able(task, s.tier)
                .map(|m| ModelChoice {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    bytes: m.bytes() as f64,
                    vram_mb: m.vram_mb,
                    blocked: self.block_within(m, hw, s.max_vram_mb),
                })
                .collect();
            if v.len() > 1 {
                choices.insert(task.clone(), v);
            }
        }
        let (blocked, vram_mb, all) = self.heaviest(&s, hw);
        ModelOptions {
            presets,
            current,
            choices,
            bytes: all.iter().map(|m| m.bytes() as f64).sum(),
            vram_mb,
            blocked,
            vram_usable_mb: crate::hardware::main_gpu(&hw.gpus)
                .filter(|_| gpu)
                .map(|g| g.vram_total_mb.saturating_sub(BESIDE_MB)),
            vram_most_mb: MOST_MB,
            speed: SpeedBasis::Unknown,
        }
    }

    /// Whether the balanced preset would start `models`, or what it has in their place, with less
    /// free memory.
    pub fn smaller(&self, models: &[&ModelSpec], s: &ModelSettings) -> bool {
        let of = self.with_preset(PresetId::Balanced, true, s);
        if of.tier == s.tier && of.overrides == s.overrides {
            return false;
        }
        let now = models.iter().map(|m| m.vram_to_start()).max();
        let then = models
            .iter()
            .flat_map(|m| &m.tasks)
            .filter_map(|t| self.resolve(t, of.tier, &of.overrides))
            .map(|m| m.vram_to_start())
            .max();
        then.is_some() && then < now
    }

    /// Whether these settings can work here. The text is for the log and for clients that do not
    /// ask for the options.
    pub fn check(&self, s: &ModelSettings, hw: &HardwareInfo) -> Result<(), String> {
        let s = ModelSettings {
            tier: if s.tier == ModelTier::Auto { hw.recommended_tier } else { s.tier },
            ..s.clone()
        };
        if s.tier == ModelTier::Off {
            return Ok(());
        }
        for (task, id) in s.overrides.iter().filter(|o| !o.1.is_empty()) {
            // Tasks without a language stand for all of them, and other entries come from
            // `models.json` of the user.
            let family = task.split('.').next().unwrap_or(task);
            let m = self
                .get(id)
                .ok_or_else(|| format!("models.overrides.{task}: there is no model {id}"))?;
            if !m.tasks.iter().any(|t| t == task || t.starts_with(&format!("{family}."))) {
                return Err(format!("models.overrides.{task}: {id} cannot do this"));
            }
            if let Some(b) = self
                .block_within(m, hw, s.max_vram_mb)
                .filter(|_| self.able(task, s.tier).any(|x| x.id == *id))
            {
                return Err(format!(
                    "models.overrides.{task}: {id} does not run on this computer: {b:?}"
                ));
            }
        }
        match self.heaviest(&s, hw).0 {
            Some(b) => Err(format!("models.tier: this does not run on this computer: {b:?}")),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kara_core::{AppSettings, GpuInfo, Lang, Scenario};

    fn pc(vram: Option<u32>, ram_mb: u32, threads: u32) -> HardwareInfo {
        let gpus: Vec<GpuInfo> = vram
            .into_iter()
            .map(|v| GpuInfo {
                name: "g".into(),
                vram_total_mb: v,
                vram_free_mb: v,
                cuda: true,
                mps: false,
                old: false,
            })
            .collect();
        with_gpus(gpus, ram_mb, threads)
    }
    /// `share` as in `apple_gpu`.
    fn mac(share: u32, ram_mb: u32) -> HardwareInfo {
        let (vram_total_mb, vram_free_mb) = (share, share);
        let g = GpuInfo {
            name: "Apple M2".into(),
            vram_total_mb,
            vram_free_mb,
            cuda: false,
            mps: true,
            old: false,
        };
        with_gpus(vec![g], ram_mb, 8)
    }
    fn with_gpus(gpus: Vec<GpuInfo>, ram_mb: u32, threads: u32) -> HardwareInfo {
        HardwareInfo {
            os: String::new(),
            cpu: String::new(),
            cores: threads / 2,
            threads,
            ram_mb,
            recommended_tier: crate::recommend_tier(&gpus, ram_mb, threads),
            gpus,
            disk_free_gb: 100.0,
        }
    }
    fn settings() -> ModelSettings {
        AppSettings::for_scenario(Scenario::Personal, String::new()).models
    }
    fn show(hw: &HardwareInfo) -> Vec<(PresetId, bool, bool)> {
        Manifest::embedded()
            .options(&settings(), hw)
            .presets
            .iter()
            .map(|p| (p.id, p.blocked.is_none(), p.recommended))
            .collect()
    }

    /// How many of the five run, and which one is recommended.
    fn reach(hw: &HardwareInfo) -> (usize, Option<PresetId>) {
        let v = show(hw);
        let n = v.iter().take_while(|p| p.1).count();
        assert!(v[n..].iter().all(|p| !p.1), "nothing above one that does not run: {v:?}");
        (n, v.iter().find(|p| p.2).map(|p| p.0))
    }

    #[test]
    fn presets_follow_the_hardware() {
        use PresetId::*;
        assert_eq!(reach(&pc(Some(12_282), 32_000, 16)), (5, Some(Best)));
        // They fit, but only while nothing else uses the card.
        assert_eq!(reach(&pc(Some(8_192), 32_000, 16)), (5, Some(Balanced)));
        assert_eq!(reach(&pc(Some(6_144), 16_000, 8)), (5, Some(Balanced)));
        assert_eq!(reach(&pc(Some(4_096), 16_000, 8)), (3, Some(Balanced)));
        // The processor has two.
        assert_eq!(reach(&pc(None, 32_000, 16)), (2, Some(Fastest)));
        assert_eq!(reach(&pc(Some(2_048), 16_000, 8)), (2, Some(Fastest)));
        assert_eq!(reach(&pc(None, 3_000, 2)), (0, None));
    }
    #[test]
    fn a_card_that_is_too_old_is_named_as_the_reason() {
        let mut hw = pc(Some(8_192), 16_000, 8);
        (hw.gpus[0].cuda, hw.gpus[0].old) = (false, true);
        hw.recommended_tier = crate::recommend_tier(&hw.gpus, 16_000, 8);
        assert_eq!(reach(&hw), (2, Some(PresetId::Fastest)));
        let o = Manifest::embedded().options(&settings(), &hw);
        assert_eq!(o.presets[4].blocked, Some(ModelBlock::OldGpu));
        assert_eq!(o.vram_usable_mb, None);
    }
    #[test]
    fn settings_of_older_versions_are_still_presets() {
        let m = Manifest::embedded();
        let now = |tier, separation: Option<&str>, hw: &HardwareInfo| {
            let overrides =
                separation.map(|x| ("separation".to_string(), x.to_string())).into_iter().collect();
            m.options(&ModelSettings { tier, overrides, ..settings() }, hw).current
        };
        let (card, none) = (pc(Some(12_282), 32_000, 16), pc(None, 32_000, 16));
        assert_eq!(now(ModelTier::Standard, None, &card), Some(PresetId::Fastest));
        assert_eq!(now(ModelTier::Max, None, &card), Some(PresetId::Best));
        assert_eq!(now(ModelTier::Auto, None, &card), Some(PresetId::Best));
        assert_eq!(now(ModelTier::Light, None, &none), Some(PresetId::Fastest));
        let onnx = Some("melband-roformer-kim-onnx");
        assert_eq!(now(ModelTier::Light, onnx, &none), Some(PresetId::Faster));
        // The former fast one was slower and less clean than what replaces it.
        assert_eq!(now(ModelTier::Standard, Some("htdemucs-ft-vocals"), &card), None);
    }
    #[test]
    fn the_memory_limit_decides_what_can_be_saved() {
        let (m, hw) = (Manifest::embedded(), pc(Some(12_282), 32_000, 16));
        let of = |mb| {
            let s = ModelSettings { tier: ModelTier::Max, max_vram_mb: mb, ..settings() };
            (m.check(&s, &hw).is_ok(), m.options(&s, &hw))
        };
        assert!(of(None).0 && of(Some(4_800)).0 && !of(Some(4_000)).0);
        let (_, o) = of(Some(4_000));
        assert!(o.blocked.is_some());
        // The page compares these two itself.
        assert!(o.presets.iter().all(|p| p.blocked.is_none()));
        let need: Vec<u32> = o.presets.iter().map(|p| p.need_mb).collect();
        assert_eq!(need, [2_100, 2_200, 2_200, 4_800, 4_800]);
        assert_eq!(o.vram_usable_mb, Some(12_282 - BESIDE_MB));
    }
    #[test]
    fn every_graphics_card_leaves_something_to_choose() {
        for mb in (1_000..=16_500).step_by(50) {
            let hw = pc(Some(mb), 16_000, 8);
            assert!(show(&hw).iter().any(|p| p.1 && p.2), "{mb} MB");
            let auto = ModelSettings { tier: ModelTier::Auto, ..settings() };
            assert!(Manifest::embedded().check(&auto, &hw).is_ok(), "{mb} MB");
        }
    }
    #[test]
    fn presets_for_macs() {
        use PresetId::*;
        // Too little memory for the GPU: the same as any computer without one.
        assert_eq!(show(&mac(3_072, 8_192)), show(&pc(None, 8_192, 8)));
        assert!(show(&mac(3_072, 8_192)).iter().any(|p| p.2), "something runs");
        let tiers = |hw: &HardwareInfo| {
            Manifest::embedded()
                .options(&settings(), hw)
                .presets
                .into_iter()
                .map(|p| (p.tier, p.overrides.len()))
                .collect::<Vec<_>>()
        };
        assert_eq!(tiers(&mac(3_072, 8_192)), tiers(&pc(None, 8_192, 8)));
        // It fits, but it has to be chosen.
        assert_eq!(reach(&mac(10_922, 16_384)), (5, Some(Balanced)));
        assert_eq!(reach(&mac(16_384, 24_576)), (5, Some(Best)));
        assert_eq!(tiers(&mac(10_922, 16_384)), tiers(&pc(Some(8_192), 16_384, 8)));
        // Its memory belongs to everything, so there is no limit to set.
        let o = Manifest::embedded().options(&settings(), &mac(10_922, 16_384));
        assert_eq!(o.vram_usable_mb, None);
    }
    #[test]
    fn every_preset_that_is_offered_passes_the_check_in_any_language() {
        let m = Manifest::embedded();
        for hw in [
            pc(Some(24_000), 64_000, 24),
            pc(Some(12_282), 32_000, 16),
            pc(Some(8_192), 16_000, 8),
            pc(Some(6_144), 16_000, 8),
            pc(Some(4_096), 16_000, 8),
            pc(None, 32_000, 16),
            pc(None, 8_000, 4),
            pc(None, 4_000, 2),
            mac(3_072, 8_192),
            mac(10_922, 16_384),
            mac(16_384, 24_576),
        ] {
            for l in [
                vec![Lang::Zh, Lang::Ja, Lang::Ko, Lang::En],
                vec![Lang::Nan, Lang::Yue],
                vec![Lang::En],
            ] {
                let s = ModelSettings { languages: l, ..settings() };
                for p in m.options(&s, &hw).presets {
                    let of = ModelSettings {
                        tier: p.tier,
                        overrides: p.overrides.clone(),
                        split_backing: p.split_backing,
                        short_pieces: p.short_pieces,
                        ..s.clone()
                    };
                    assert_eq!(
                        m.check(&of, &hw).is_ok(),
                        p.blocked.is_none(),
                        "{:?} {:?} {:?}",
                        hw.gpus,
                        p.id,
                        p.blocked
                    );
                    // Whatever the choices say can be combined with the rest.
                    if p.blocked.is_some() {
                        continue;
                    }
                    let o = m.options(&of, &hw);
                    assert_eq!(o.current, Some(p.id));
                    for (task, list) in o.choices {
                        for c in list {
                            let one = ModelSettings {
                                overrides: of
                                    .overrides
                                    .clone()
                                    .into_iter()
                                    .chain([(task.clone(), c.id.clone())])
                                    .collect(),
                                ..of.clone()
                            };
                            assert_eq!(
                                m.check(&one, &hw).is_ok(),
                                c.blocked.is_none(),
                                "{task} {} {:?}",
                                c.id,
                                c.blocked
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn smaller_models_are_only_offered_where_they_help() {
        let m = Manifest::embedded();
        let max = ModelSettings { tier: ModelTier::Max, ..settings() };
        let of = |s: &ModelSettings, tasks: &[&str]| {
            m.smaller(
                &tasks
                    .iter()
                    .map(|t| m.resolve(t, s.tier, &s.overrides).unwrap())
                    .collect::<Vec<_>>(),
                s,
            )
        };
        assert!(["asr.ja", "asr.en", "asr.nan"].iter().all(|t| of(&max, &[t])));
        // The rest is the same in the balanced preset, or uses smaller pieces by itself.
        assert!(
            !of(&max, &["separation", "separation.karaoke"])
                && !of(&max, &["f0", "notes", "beats"])
                && !of(&max, &["align.ja"])
                && !of(&max, &["separation.voices"])
        );
        let own = ModelSettings {
            tier: ModelTier::Standard,
            overrides: [("asr.ja".to_string(), "whisper-large-v3".to_string())].into(),
            ..settings()
        };
        assert!(
            of(&own, &["asr.ja"])
                && !of(&ModelSettings { overrides: Default::default(), ..own }, &["asr.ja"])
        );
    }
    #[test]
    fn nonsense_is_refused() {
        let (m, hw) = (Manifest::embedded(), pc(Some(12_282), 32_000, 16));
        let with = |t: &str, id: &str| ModelSettings {
            tier: ModelTier::Max,
            overrides: [(t.to_string(), id.to_string())].into(),
            ..settings()
        };
        assert!(
            m.check(&with("separation", "rmvpe"), &hw).is_err()
                && m.check(&with("asr.ja", "nothing"), &hw).is_err()
        );
        assert!(
            m.check(&with("asr.ja", "whisper-large-v3"), &hw).is_ok()
                && m.check(&with("asr", "whisper-large-v3"), &hw).is_ok()
        );
        assert!(
            m.check(
                &ModelSettings { tier: ModelTier::Max, ..settings() },
                &pc(Some(4_096), 16_000, 8)
            )
            .is_err()
        );
        assert!(
            m.check(&ModelSettings { tier: ModelTier::Off, ..settings() }, &pc(None, 1_000, 1))
                .is_ok()
        );
    }
}
