//! How long processing takes: the time of every step on the test machine, and how this computer
//! compares with it.

use crate::models::{Manifest, on_gpu, short_pieces};
use kara_core::{
    HardwareInfo, Lang, ModelOptions, ModelSettings, ModelTier, PresetStep, SpeedBasis, StepId,
    StepRun,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

/// Seconds for a song of this length on an RTX 4070 SUPER with a Ryzen 7 7800X3D. The models for
/// the processor were timed on eight cores of the latter. See BENCHMARK.md.
const SONG_MS: f32 = 240_000.0;
/// Telling the language of a song, which needs no model of its own.
const LANGUAGE_S: f32 = 13.0;
/// Work that is the same for every preset.
const OTHER_S: f32 = 9.8;

/// `(level, [(memory in MB, seconds)])`
type Cost = (u8, &'static [(u32, f32)]);

fn separation(id: &str, short: bool) -> Option<Cost> {
    Some(match (id, short) {
        ("mel-roformer-kim", _) => (0, &[(0, 11.3)]),
        ("bs-roformer-leap-xe", true) => (1, &[(0, 22.9)]),
        ("bs-roformer-leap-xe", false) => (2, &[(0, 29.3)]),
        ("htdemucs-ft-vocals-onnx", _) => (0, &[(0, 230.0)]),
        ("melband-roformer-kim-onnx", _) => (1, &[(0, 420.0)]),
        _ => return None,
    })
}
fn backing(id: &str, short: bool) -> Option<Cost> {
    Some(match (id, short) {
        ("bs-roformer-karaoke-anvuew", true) => (0, &[(0, 12.8)]),
        ("bs-roformer-karaoke-anvuew", false) => (1, &[(0, 14.7)]),
        ("bs-roformer-karaoke-anvuew-cpu", _) => (0, &[(0, 300.0)]),
        _ => return None,
    })
}
fn lyrics(id: &str) -> Option<Cost> {
    Some(match id {
        "qwen3-asr-0.6b" | "cohere-transcribe-2-nano" => {
            (0, &[(3_200, 7.1), (2_700, 8.7), (2_250, 9.9), (0, 11.6)])
        }
        "qwen3-asr-1.7b" | "cohere-transcribe-2" | "firered-asr2-aed" => {
            (1, &[(5_600, 14.7), (5_100, 16.2), (0, 19.0)])
        }
        _ => return None,
    })
}
fn notes(id: &str) -> Option<Cost> {
    Some(match id {
        "game-1.0.3-medium" => (0, &[(0, 11.6)]),
        "game-1.0.3-large" => (1, &[(0, 16.0)]),
        _ => return None,
    })
}

impl Manifest {
    /// The steps of these settings and how long they take on the test machine. `None` if one of the
    /// models was not timed.
    pub(crate) fn steps(&self, s: &ModelSettings) -> Option<Vec<PresetStep>> {
        let of = |task: &str| self.resolve(task, s.tier, &s.overrides).map(|m| m.id.as_str());
        let short = short_pieces(s);
        let step = |id, (level, runs): Cost, more: f32| PresetStep {
            id,
            level,
            runs: runs
                .iter()
                .map(|(vram_mb, seconds)| StepRun { vram_mb: *vram_mb, seconds: seconds + more })
                .collect(),
        };
        let mut out = vec![];
        if s.tier == ModelTier::Light {
            out.push(step(
                StepId::Separation,
                separation(&self.native_separator(&s.overrides)?.id, short)?,
                0.0,
            ));
            if s.split_backing {
                out.push(step(
                    StepId::Backing,
                    backing("bs-roformer-karaoke-anvuew-cpu", short)?,
                    0.0,
                ));
            }
            // One model does both, and the pitch is a small one.
            out.push(step(StepId::Lyrics, (0, &[(0, 60.0)]), 0.0));
            out.push(step(StepId::Timing, (0, &[(0, 30.0)]), 0.0));
            out.push(step(StepId::Pitch, (0, &[(0, 5.0)]), 0.0));
        } else {
            out.push(step(StepId::Separation, separation(of("separation")?, short)?, 0.0));
            if s.split_backing {
                let id = of("separation.karaoke")?;
                out.push(step(StepId::Backing, backing(id, short)?, 0.0));
            }
            let tasks = s.languages.iter().map(|l| crate::models::lang_task("asr", *l));
            let all: Option<Vec<Cost>> = tasks.map(|t| lyrics(of(&t)?)).collect();
            let slowest = all?.into_iter().max_by_key(|c| c.0)?;
            let more = if s.languages.len() > 1 { LANGUAGE_S } else { 0.0 };
            out.push(step(StepId::Lyrics, slowest, more));
            let lang = s.languages.first().copied().unwrap_or(Lang::Unknown);
            let several =
                self.aligners(&crate::models::lang_task("align", lang), s.tier, &s.overrides).len()
                    > 1;
            out.push(step(
                StepId::Timing,
                if several { (1, &[(0, 7.7)]) } else { (0, &[(0, 7.2)]) },
                0.0,
            ));
            out.push(step(StepId::Pitch, notes(of("notes")?)?, 0.0));
        }
        out.push(step(StepId::Other, (0, &[(0, OTHER_S)]), 0.0));
        Some(out)
    }
}
/// With `limit` MB of graphics memory.
fn seconds(s: &PresetStep, limit: Option<u32>) -> f32 {
    let limit = limit.unwrap_or(u32::MAX);
    s.runs.iter().find(|r| r.vram_mb <= limit).or(s.runs.last()).map_or(0.0, |r| r.seconds)
}

/// The stage of an import that a step belongs to. `Other` is spread over all of them.
fn stage(s: StepId) -> Option<&'static str> {
    Some(match s {
        StepId::Separation | StepId::Backing => "separate",
        StepId::Lyrics => "transcribe",
        StepId::Timing => "align",
        StepId::Pitch => "melody",
        StepId::Other => return None,
    })
}

/// How fast cards are compared with an RTX 4070 SUPER, roughly, from their computing power on
/// paper. Laptops and unknown cards of a series are handled in [`guess`].
const CARDS: [(&str, f32); 44] = [
    ("5090", 2.2),
    ("5080", 1.5),
    ("5070 TI", 1.25),
    ("5070", 0.95),
    ("5060 TI", 0.7),
    ("5060", 0.57),
    ("5050", 0.4),
    ("4090", 2.0),
    ("4080", 1.4),
    ("4070 TI SUPER", 1.2),
    ("4070 TI", 1.1),
    ("4070 SUPER", 1.0),
    ("4070", 0.85),
    ("4060 TI", 0.62),
    ("4060", 0.47),
    ("4050", 0.4),
    ("3090 TI", 1.15),
    ("3090", 1.05),
    ("3080 TI", 1.0),
    ("3080", 0.9),
    ("3070 TI", 0.7),
    ("3070", 0.63),
    ("3060 TI", 0.54),
    ("3060", 0.42),
    ("3050", 0.3),
    ("2080 TI", 0.55),
    ("2080 SUPER", 0.47),
    ("2080", 0.44),
    ("2070 SUPER", 0.4),
    ("2070", 0.35),
    ("2060 SUPER", 0.34),
    ("2060", 0.3),
    ("1660 TI", 0.22),
    ("1660 SUPER", 0.21),
    ("1660", 0.2),
    ("1650 SUPER", 0.18),
    ("1650", 0.13),
    ("A6000", 1.1),
    ("A5000", 0.8),
    ("A4000", 0.55),
    ("A2000", 0.25),
    ("T1000", 0.1),
    ("T600", 0.08),
    ("T500", 0.07),
];
/// How many times as long as on the test machine processing takes with this card, or `None` if its
/// name says nothing. About a third of the time goes to loading and to the processor.
fn guess(card: &str) -> Option<f32> {
    let name = card.to_uppercase();
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    let has = |model: &str| {
        let m: Vec<&str> = model.split(' ').collect();
        words.windows(m.len()).any(|w| w == m)
    };
    // The longer names come first within a series.
    let mut rel = CARDS.iter().find(|c| has(c.0))?.1;
    if words.iter().any(|w| ["LAPTOP", "MOBILE", "Q"].contains(w)) {
        rel *= 0.7
    }
    Some(0.3 + 0.7 / rel)
}

/// Times of this computer divided by those of the test machine.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Seen {
    #[serde(default)]
    test: Option<f32>,
    /// By stage, from songs.
    #[serde(default)]
    songs: BTreeMap<String, f32>,
}
impl Seen {
    fn mean(&self) -> Option<f32> {
        let n = self.songs.len() as f32;
        (n > 0.0).then(|| self.songs.values().sum::<f32>() / n)
    }
    fn basis(&self, device: &str) -> SpeedBasis {
        // Without the separation, which takes the longest, a song says too little.
        if self.songs.contains_key("separate") {
            SpeedBasis::Songs
        } else if self.test.is_some() {
            SpeedBasis::Test
        } else if guess(device).is_some() {
            SpeedBasis::Guess
        } else {
            SpeedBasis::Unknown
        }
    }
    fn factor(&self, device: &str, stage: Option<&str>) -> f32 {
        stage
            .and_then(|s| self.songs.get(s).copied())
            .or(self.test)
            .or_else(|| self.mean())
            .or_else(|| guess(device))
            .unwrap_or(1.0)
    }
}

/// What was learned on this computer, by graphics card or processor.
pub struct Speed {
    file: Option<PathBuf>,
    seen: Mutex<BTreeMap<String, Seen>>,
}
impl Speed {
    pub fn open(file: &Path) -> Self {
        let seen = std::fs::read(file)
            .ok()
            .and_then(|b| {
                serde_json::from_slice(&b)
                    .inspect_err(|e| tracing::warn!(error = %e, "speed.json is unreadable"))
                    .ok()
            })
            .unwrap_or_default();
        Self { file: Some(file.to_path_buf()), seen: Mutex::new(seen) }
    }
    /// Remembers nothing.
    pub fn none() -> Self {
        Self { file: None, seen: Default::default() }
    }
    fn seen(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Seen>> {
        self.seen.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn note(&self, device: String, f: impl FnOnce(&mut Seen)) {
        let mut all = self.seen();
        f(all.entry(device).or_default());
        if let Some(file) = &self.file {
            let write = || {
                if let Some(d) = file.parent() {
                    std::fs::create_dir_all(d)?
                }
                let part = file.with_extension("part");
                std::fs::write(&part, serde_json::to_vec_pretty(&*all)?)?;
                std::fs::rename(part, file)
            };
            if let Err(e) = write() {
                tracing::warn!(error = %e, "cannot save the speed of this computer")
            }
        }
    }

    pub fn basis(&self, tier: ModelTier, hw: &HardwareInfo) -> SpeedBasis {
        let d = device(tier, hw);
        self.seen().get(&d).cloned().unwrap_or_default().basis(&d)
    }
    /// A stage of a song is done. `ms` is without any waiting.
    pub fn learn(
        &self,
        name: &str,
        ms: f32,
        song_ms: u32,
        m: &Manifest,
        s: &ModelSettings,
        hw: &HardwareInfo,
    ) {
        if song_ms < 60_000 || !ms.is_finite() || ms <= 0.0 {
            return;
        }
        let expected: f32 = m
            .steps(s)
            .into_iter()
            .flatten()
            .filter(|x| stage(x.id) == Some(name))
            .map(|x| seconds(&x, s.max_vram_mb))
            .sum();
        // Loading the models does not depend on the length.
        let expected = expected * (0.2 + 0.8 * song_ms as f32 / SONG_MS);
        let ratio = ms / 1000.0 / expected;
        // Words that are known need no recognition, and what failed is over at once.
        if !(0.05..=60.0).contains(&ratio) {
            return;
        }
        self.note(device(s.tier, hw), |x| {
            let v = x.songs.entry(name.to_string()).or_insert(ratio);
            *v = *v * 0.6 + ratio * 0.4;
        })
    }
    /// The result of [`crate::Router::test_speed`].
    pub(crate) fn tested(&self, ratio: f32, tier: ModelTier, hw: &HardwareInfo) {
        if (0.05..=60.0).contains(&ratio) {
            self.note(device(tier, hw), |x| x.test = Some(ratio))
        }
    }
    /// Turns the times of the test machine into those of this one.
    pub fn apply(&self, o: &mut ModelOptions, hw: &HardwareInfo) {
        let tier = if on_gpu(hw) { ModelTier::Max } else { ModelTier::Light };
        let d = device(tier, hw);
        let seen = self.seen().get(&d).cloned().unwrap_or_default();
        o.speed = seen.basis(&d);
        for s in o.presets.iter_mut().flat_map(|p| &mut p.steps) {
            let f = seen.factor(&d, stage(s.id));
            for r in &mut s.runs {
                r.seconds *= f
            }
        }
    }
}
/// What does the work with this tier.
fn device(tier: ModelTier, hw: &HardwareInfo) -> String {
    if tier != ModelTier::Light {
        let g = crate::hardware::main_gpu(&hw.gpus).or_else(|| hw.gpus.iter().find(|g| g.mps));
        if let Some(g) = g {
            return g.name.clone();
        }
    }
    hw.cpu.clone()
}
/// Seconds that the test machine needs to separate a song of four minutes with these settings.
pub(crate) fn separating(m: &Manifest, s: &ModelSettings) -> Option<f32> {
    let of = m.steps(s)?.into_iter().filter(|x| stage(x.id) == Some("separate"));
    Some(of.map(|x| seconds(&x, s.max_vram_mb)).sum())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kara_core::{AppSettings, GpuInfo, PresetId, Scenario};

    fn pc(card: &str) -> HardwareInfo {
        let gpus: Vec<GpuInfo> = (!card.is_empty())
            .then(|| GpuInfo {
                name: card.into(),
                vram_total_mb: 12_282,
                vram_free_mb: 0,
                cuda: true,
                mps: false,
                old: false,
            })
            .into_iter()
            .collect();
        HardwareInfo {
            os: String::new(),
            cpu: "CPU".into(),
            cores: 8,
            threads: 16,
            ram_mb: 32_000,
            recommended_tier: crate::recommend_tier(&gpus, 32_000, 16),
            gpus,
            disk_free_gb: 100.0,
        }
    }
    fn settings(tier: ModelTier) -> ModelSettings {
        ModelSettings {
            tier,
            ..AppSettings::for_scenario(Scenario::Personal, String::new()).models
        }
    }
    fn totals(sp: &Speed, hw: &HardwareInfo) -> (SpeedBasis, Vec<f32>) {
        let mut o = Manifest::embedded().options(&settings(ModelTier::Auto), hw);
        sp.apply(&mut o, hw);
        let of = |s: &Vec<PresetStep>| s.iter().map(|s| seconds(s, None)).sum::<f32>();
        (o.speed, o.presets.iter().map(|p| of(&p.steps)).collect())
    }

    #[test]
    fn every_preset_was_timed_and_each_takes_longer() {
        for card in ["NVIDIA GeForce RTX 4070 SUPER", ""] {
            let hw = pc(card);
            let (_, t) = totals(&Speed::none(), &hw);
            let usable = if card.is_empty() { 2 } else { 5 };
            assert!(t[..usable].iter().all(|s| *s > 0.0), "{t:?}");
            assert!(t[..usable].windows(2).all(|w| w[0] < w[1]), "{t:?}");
        }
    }
    #[test]
    fn less_memory_takes_longer_and_never_changes_the_models() {
        let o = Manifest::embedded().options(&settings(ModelTier::Max), &pc("x"));
        let best = o.presets.iter().find(|p| p.id == PresetId::Best).unwrap();
        let words = best.steps.iter().find(|s| s.id == StepId::Lyrics).unwrap();
        assert!(seconds(words, None) < seconds(words, Some(5_200)));
        assert!(seconds(words, Some(5_200)) < seconds(words, Some(4_800)));
        assert_eq!(words.level, 1);
    }
    #[test]
    fn the_card_gives_a_first_idea() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.02;
        assert!(near(guess("NVIDIA GeForce RTX 4070 SUPER").unwrap(), 1.0));
        assert!(near(guess("NVIDIA GeForce RTX 4070").unwrap(), 0.3 + 0.7 / 0.85));
        assert!(near(guess("NVIDIA GeForce RTX 4070 Ti SUPER").unwrap(), 0.3 + 0.7 / 1.2));
        assert!(guess("NVIDIA GeForce RTX 3060 Laptop GPU") > guess("NVIDIA GeForce RTX 3060"));
        assert!(guess("NVIDIA GeForce GTX 1650").unwrap() > 4.0);
        assert!(guess("Apple M2").is_none() && guess("AMD Ryzen 7 7800X3D").is_none());
        assert_eq!(totals(&Speed::none(), &pc("NVIDIA GeForce RTX 3060")).0, SpeedBasis::Guess);
        assert_eq!(totals(&Speed::none(), &pc("Something")).0, SpeedBasis::Unknown);
        assert_eq!(totals(&Speed::none(), &pc("")).0, SpeedBasis::Unknown);
    }
    #[test]
    fn a_test_and_then_songs_replace_the_guess() {
        let d = tempfile::tempdir().unwrap();
        let file = d.path().join("speed.json");
        let (sp, hw) = (Speed::open(&file), pc("NVIDIA GeForce RTX 3060"));
        let (m, s) = (Manifest::embedded(), settings(ModelTier::Max));
        let base = totals(&Speed::none(), &pc("NVIDIA GeForce RTX 4070 SUPER")).1[4];
        sp.tested(3.0, s.tier, &hw);
        let (basis, t) = totals(&sp, &hw);
        assert_eq!(basis, SpeedBasis::Test);
        assert!((t[4] / base - 3.0).abs() < 0.01);

        // Twice as slow in every step, with a song of two minutes.
        for _ in 0..4 {
            for (name, ms) in [
                ("separate", 88_000.0),
                ("transcribe", 55_400.0),
                ("align", 15_400.0),
                ("melody", 32_000.0),
            ] {
                sp.learn(name, ms * 0.6, 120_000, &m, &s, &hw);
            }
        }
        let sp = Speed::open(&file);
        let (basis, t) = totals(&sp, &hw);
        assert_eq!(basis, SpeedBasis::Songs);
        assert!(
            (t[0] / totals(&Speed::none(), &pc("NVIDIA GeForce RTX 4070 SUPER")).1[0] - 2.0).abs()
                < 0.25
        );
        // Another card starts anew, and what makes no sense is left out.
        assert_eq!(totals(&sp, &pc("NVIDIA GeForce RTX 4090")).0, SpeedBasis::Guess);
        let other = pc("NVIDIA GeForce RTX 4090");
        sp.learn("separate", 100.0, 240_000, &m, &s, &other);
        sp.learn("fetch", 9_000.0, 240_000, &m, &s, &other);
        sp.learn("separate", 9_000.0, 20_000, &m, &s, &other);
        assert_eq!(totals(&sp, &other).0, SpeedBasis::Guess);
    }
}
